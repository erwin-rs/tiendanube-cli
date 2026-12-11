use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write;

use anyhow::{Context, Result, bail};
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::NamedTempFile;

use crate::{
    catalog,
    client::{Api, format_error},
    state,
    workflows::text_of,
};

const PAGE_SIZE: u64 = 200;
const SAMPLE_SIZE: usize = 10;
const FIELDS: &str = "id,name,published,variants.id,variants.sku,variants.price,variants.stock,variants.stock_management";
const EXPORT_ERROR: &str = "Could not save the catalog CSV. Next step: check the local Tiendanube data directory and retry.";

#[derive(Args, Deserialize)]
#[serde(default)]
pub(crate) struct AuditOptions {
    /// Filtra por visibilidad publicada (true o false). Por defecto revisa todos los productos.
    #[arg(long)]
    published: Option<bool>,
    /// Busca por nombre, etiqueta o SKU con el filtro de Tiendanube.
    #[arg(long)]
    q: Option<String>,
    /// Incluye variantes con stock controlado inferior a este número.
    #[arg(long)]
    stock_below: Option<u32>,
    /// Cantidad máxima de coincidencias en el resumen (0 a 50).
    #[arg(long, default_value_t = SAMPLE_SIZE)]
    sample_limit: usize,
    /// Productos por página (1 a 200).
    #[arg(long, default_value_t = PAGE_SIZE)]
    per_page: u64,
    /// Guarda todas las variantes coincidentes en un CSV local.
    #[arg(long)]
    export_csv: bool,
}

impl Default for AuditOptions {
    fn default() -> Self {
        Self {
            published: None,
            q: None,
            stock_below: None,
            sample_limit: SAMPLE_SIZE,
            per_page: PAGE_SIZE,
            export_csv: false,
        }
    }
}

#[derive(Serialize)]
struct Row<'a> {
    product_id: u64,
    variant_id: u64,
    name: &'a str,
    sku: Option<&'a str>,
    published: bool,
    stock: Option<i64>,
    stock_management: bool,
    price: &'a Value,
}

impl<'a> Row<'a> {
    fn new(product_id: u64, product: &'a Value, variant: &'a Value) -> Option<Self> {
        let stock_management = variant["stock_management"].as_bool()?;
        let stock = if stock_management {
            Some(variant["stock"].as_i64()?)
        } else {
            None
        };
        let name = text_of(&product["name"], "es");
        Some(Self {
            product_id,
            variant_id: variant["id"].as_u64()?,
            name,
            sku: variant["sku"].as_str(),
            published: product["published"].as_bool()?,
            stock,
            stock_management,
            price: &variant["price"],
        })
    }

    fn write_csv(&self, writer: &mut csv::Writer<NamedTempFile>) -> Result<()> {
        let product_id = self.product_id.to_string();
        let variant_id = self.variant_id.to_string();
        let price = match self.price {
            Value::Number(number) => Cow::Owned(number.to_string()),
            Value::String(text) => spreadsheet_text(text),
            _ => Cow::Borrowed(""),
        };
        writer
            .write_record([
                product_id.as_str(),
                variant_id.as_str(),
                &spreadsheet_text(self.name),
                &spreadsheet_text(self.sku.unwrap_or_default()),
                if self.published { "true" } else { "false" },
                &self
                    .stock
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                if self.stock_management {
                    "true"
                } else {
                    "false"
                },
                &price,
            ])
            .context(EXPORT_ERROR)
    }
}

fn spreadsheet_text(value: &str) -> Cow<'_, str> {
    if value.starts_with(['\t', '\r', '\n'])
        || value
            .trim_start()
            .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
    {
        Cow::Owned(format!("'{value}"))
    } else {
        Cow::Borrowed(value)
    }
}

fn open_report() -> Result<csv::Writer<NamedTempFile>> {
    let mut file = tempfile::Builder::new()
        .prefix("catalogo-")
        .suffix(".csv")
        .tempfile_in(state::ensure_dir()?)
        .context(EXPORT_ERROR)?;
    file.write_all("\u{feff}".as_bytes())
        .context(EXPORT_ERROR)?;
    let mut writer = csv::Writer::from_writer(file);
    writer
        .write_record([
            "product_id",
            "variant_id",
            "name",
            "sku",
            "published",
            "stock",
            "stock_management",
            "price",
        ])
        .context(EXPORT_ERROR)?;
    Ok(writer)
}

pub(crate) async fn audit(api: &Api, options: AuditOptions, local_files: bool) -> Result<Value> {
    if options.sample_limit > 50 || !(1..=PAGE_SIZE).contains(&options.per_page) {
        bail!(
            "Invalid report size. Next step: use sample_limit from 0 to 50 and per_page from 1 to 200."
        );
    }
    if options.export_csv && !local_files {
        bail!(
            "CSV export writes a local file. Next step: use the native CLI or MCP over stdio, or omit export_csv."
        );
    }
    let mut writer = options.export_csv.then(open_report).transpose()?;
    let mut products = HashSet::new();
    let mut variants = HashSet::new();
    let mut sample = Vec::new();
    let mut failed_sample = Vec::new();
    let mut total = None;
    let mut failed_products = 0;
    let mut failed_variants = 0;
    let mut unlimited_variants = 0;
    let mut matched = 0;
    let mut page = 1;
    loop {
        let query = json!({"page":page,"per_page":options.per_page,"fields":FIELDS,
            "published":options.published,"q":options.q,"sort_by":"created-at-ascending"});
        let response = match api.request("GET", "/products", None, &query, None).await {
            Ok(response) => response,
            Err(error) if catalog::last_page_error(&error) => break,
            Err(error) => bail!("{}", format_error(&error, "read_products")),
        };
        total = total.or_else(|| catalog::page_total(&response.headers));
        let items = response.data.as_array().context(
            "Unexpected product list response. Next step: check the store connection and retry.",
        )?;
        if items.is_empty() {
            break;
        }
        let mut new_products = 0;
        for product in items {
            let Some(product_id) = product["id"].as_u64() else {
                failed_products += 1;
                continue;
            };
            if !products.insert(product_id) {
                continue;
            }
            new_products += 1;
            let Some(entries) = product["variants"]
                .as_array()
                .filter(|rows| !rows.is_empty())
            else {
                failed_products += 1;
                if failed_sample.len() < SAMPLE_SIZE {
                    failed_sample.push(json!({"product_id":product_id}));
                }
                continue;
            };
            for variant in entries {
                let Some(row) = Row::new(product_id, product, variant) else {
                    failed_variants += 1;
                    if failed_sample.len() < SAMPLE_SIZE {
                        failed_sample.push(
                            json!({"product_id":product_id,"variant_id":variant["id"].as_u64()}),
                        );
                    }
                    continue;
                };
                if !variants.insert((row.product_id, row.variant_id)) {
                    continue;
                }
                unlimited_variants += usize::from(!row.stock_management);
                if options
                    .stock_below
                    .is_some_and(|limit| row.stock.is_none_or(|stock| stock >= i64::from(limit)))
                {
                    continue;
                }
                matched += 1;
                if let Some(writer) = &mut writer {
                    row.write_csv(writer)?;
                }
                if sample.len() < options.sample_limit {
                    sample.push(serde_json::to_value(row)?);
                }
            }
        }
        if new_products == 0 {
            bail!(
                "Product pagination stopped advancing. Next step: retry the audit or narrow the product filter."
            );
        }
        if !catalog::page_has_more(
            &response.headers,
            items.len() as u64,
            page,
            options.per_page,
        ) {
            break;
        }
        page += 1;
    }
    let complete = failed_products == 0
        && failed_variants == 0
        && total.is_none_or(|count| products.len() as u64 >= count);
    let mut result = json!({"complete":complete,"products_scanned":products.len(),"variants_reviewed":variants.len(),
        "unlimited_variants":unlimited_variants,"matched_variants":matched,"sample":sample,
        "failed_products":failed_products,"failed_variants":failed_variants,"failed_sample":failed_sample,"reported_total":total});
    if let Some(writer) = writer {
        let file = writer.into_inner().context(EXPORT_ERROR)?;
        let path = file.into_temp_path().keep().context(EXPORT_ERROR)?;
        result["csv_path"] = json!(path.to_string_lossy());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::{Json, Router, extract::Query, routing::get};

    use super::*;

    #[tokio::test]
    async fn follows_pages_and_filters_tracked_variant_stock() -> Result<()> {
        let app = Router::new().route("/2026-11/42/products", get(|Query(args): Query<HashMap<String, String>>| async move {
            assert_eq!(args["per_page"], "2");
            assert_eq!(args["published"], "true");
            assert_eq!(args["q"], "taza");
            assert!(args["fields"].split(',').any(|field| field == "variants.stock_management"));
            let variant = |id, stock, tracked| json!({"id":id,"sku":"ABC","price":"100.00",
                "stock":stock,"stock_management":tracked});
            let product = |id, variants| json!({"id":id,"name":{"es":"Taza"},"published":true,"variants":variants});
            let rows = match args["page"].as_str() {
                "1" => json!([
                    product(1, vec![variant(1, Some(2), true), variant(2, None, false)]),
                    product(2, vec![variant(3, Some(3), true)]),
                ]),
                "2" => json!([product(3, vec![variant(4, Some(0), true), variant(5, None, true)])]),
                page => panic!("unexpected page {page}"),
            };
            ([("x-total-count", "3")], Json(rows))
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let api = Api::mock(
            &format!("http://{}", listener.local_addr()?),
            "fixture-secret",
        );
        let worker = tokio::spawn(async move { axum::serve(listener, app).await });
        let result = audit(
            &api,
            AuditOptions {
                per_page: 2,
                published: Some(true),
                q: Some("taza".into()),
                stock_below: Some(3),
                sample_limit: 1,
                ..AuditOptions::default()
            },
            false,
        )
        .await;
        worker.abort();
        let result = result?;
        assert_eq!(result["products_scanned"], 3);
        assert_eq!(result["variants_reviewed"], 4);
        assert_eq!(result["unlimited_variants"], 1);
        assert_eq!(result["matched_variants"], 2);
        assert_eq!(result["failed_variants"], 1);
        assert_eq!(result["complete"], false);
        assert_eq!(result["sample"].as_array().unwrap().len(), 1);
        assert_eq!(result["sample"][0]["variant_id"], 1);
        Ok(())
    }
}
