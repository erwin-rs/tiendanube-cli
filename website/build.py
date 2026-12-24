"""Generate the static GitHub Pages tree from the checked-in CLI contract. Run from repo root."""
from pathlib import Path
from html import escape as esc
import json
import re
from collections import defaultdict

base='https://erwin-rs.github.io/tiendanube-cli/'
repo='https://github.com/erwin-rs/tiendanube-cli'
release=repo+'/releases/latest'
guide=repo+'/blob/main/SKILL.md'
ver=next(line.split('"')[1] for line in Path('Cargo.toml').read_text().splitlines() if line.startswith('version ='))
lastmod='2026-12-24'
gsc_file='googleed44a463545cd910.html'
docs=Path('docs')
contract=json.loads(Path('src/data/mcp_contract.json').read_text())['tools']
endpoints={e['name']:e for e in json.loads(Path('src/data/endpoints.json').read_text())}
flags=json.loads(Path('src/data/flags.json').read_text())
assert set(flags)=={t['name'] for t in contract}
n=len(contract)
pages={}
homes={'es':'es/','en':'','pt-BR':'pt-br/'}
titles={'es':'CLI de Tiendanube | Stock y pedidos con tu agente de IA','en':'Tiendanube CLI for AI agents | Inventory and orders','pt-BR':'CLI para Nuvemshop | Estoque e pedidos com seu agente de IA'}
links={'conectar':'Conectar','stock':'Stock','pedidos':'Pedidos','precios':'Precios','comandos':'Comandos'}
def url(k):return base+'es/'+k+'/'
def plain(s):return re.sub(r'\s+',' ',re.sub(r'<[^>]+>','',s)).strip()
og_alts={
    'es':'Tiendanube CLI para agentes de IA: CLI nativa en Rust para consultar stock, pedidos y precios en Tiendanube y Nuvemshop',
    'en':'Tiendanube CLI for AI agents: standalone Rust CLI for Tiendanube and Nuvemshop inventory, orders, and pricing',
    'pt-BR':'CLI para Nuvemshop: CLI nativa em Rust para consultar estoque, pedidos e preços com agentes de IA',
}
hero_alts={
    'es':'Ilustración de una caja de envío con paquete de café y etiqueta SKU CAF-250 con stock 02',
    'en':'Illustration of a shipping box with a coffee bag and a receipt showing SKU CAF-250 with stock 02',
    'pt-BR':'Ilustração de uma caixa de envio com pacote de café e etiqueta SKU CAF-250 com estoque 02',
}
features=[
    f'{n} tools covering {len(endpoints)} named Tiendanube and Nuvemshop Admin API REST operations plus {n-len(endpoints)} local helpers',
    'Standalone native Rust binary with zero runtime dependencies (no Rust, Node.js, or Python required)',
    'Optional MCP server adapter (stdio and loopback Streamable HTTP) alongside direct agent CLI',
    'Variant-level stock audits with local CSV export (catalog-audit)',
    'Paid and unshipped order tracking, batch variant stock/price updates, and --dry-run validation',
    'Supports Tiendanube (api.tiendanube.com) and Nuvemshop Brazil (api.nuvemshop.com.br) Admin API 2026-11',
    'Confirmation safeguard (--yes) for every command that changes the store and private local credential storage',
    'Cli-craft 0.6.0 Gold (8/8 gates): RFC 9457 JSON errors on stderr with semantic exit codes (0–6), NDJSON, --items-path, private --result-file output, strict --max-bytes budgets, OUTPUT_AFTER_SUCCESS and uncertain-write guards, and ring TLS',
]
def add_page(path,title,description,body,lang='es',faq=None,howto=None):
    home=path in homes.values()
    locales={'en':'en_US','es':'es_AR','pt-BR':'pt_BR'}
    locale=locales[lang]
    here=base+path
    root='../'*path.count('/') or './'
    def link(href,name):
        current=' aria-current="page"' if href==here else ''
        return f'<a href="{href}"{current}>{name}</a>'
    languages=''.join(link(base+route,k[:2].upper()) for k,route in homes.items())
    navigation=''.join(link(url(key),name) for key,name in links.items()) if lang=='es' else link('#start','Start here' if lang=='en' else 'Começar')+link(guide,'SKILL.md')+link(release,'Downloads')
    navigation+=link(repo,'GitHub ↗')
    alternates=''.join(f'<link rel="alternate" hreflang="{k}" href="{base+route}">' for k,route in {**homes,'x-default':''}.items()) if home else ''
    og_alt_locales=''.join(f'<meta property="og:locale:alternate" content="{loc}">' for k,loc in locales.items() if k!=lang) if home else ''
    brand='Nuvemshop' if lang=='pt-BR' else 'Tiendanube'
    notice={'en':'Independent project. Tiendanube and Nuvemshop are trademarks of their owners.','pt-BR':'Projeto independente, sem vínculo com a Nuvemshop.','es':'Proyecto independiente, sin afiliación con Tiendanube ni Nuvemshop.'}[lang]
    skip={'es':'Ir al contenido','en':'Skip to content','pt-BR':'Ir ao conteúdo'}[lang]
    schema={'@context':'https://schema.org','@graph':[
        {'@type':'Person','@id':base+'#author','name':'Federico Clavero','alternateName':'erwin-rs','url':'https://github.com/erwin-rs','sameAs':['https://github.com/erwin-rs']},
        {'@type':'WebSite','@id':base+'#website','url':base,'name':'Tiendanube CLI / Nuvemshop','inLanguage':['en','es','pt-BR'],'publisher':{'@id':base+'#author'}},
        {'@type':'SoftwareApplication','@id':base+'#app','name':'Tiendanube CLI','alternateName':['tiendanube-mcp','cli-craft-tiendanube','Nuvemshop CLI','tiendanube-tools'],'applicationCategory':'DeveloperApplication','operatingSystem':'Windows x64, Linux x86_64, macOS (Apple Silicon and Intel)','softwareVersion':ver,'url':base,'downloadUrl':release,'license':'https://opensource.org/licenses/MIT','author':{'@id':base+'#author'},'offers':{'@type':'Offer','price':'0','priceCurrency':'USD'},'featureList':features},
        {'@type':'SoftwareSourceCode','@id':base+'#cli','name':'Tiendanube CLI','alternateName':['tiendanube-mcp','cli-craft-tiendanube','Nuvemshop CLI'],'codeRepository':repo,'programmingLanguage':'Rust','runtimePlatform':'Windows x64, Linux x86_64, macOS arm64/x86_64','version':ver,'license':'https://opensource.org/licenses/MIT','author':{'@id':base+'#author'},'targetProduct':{'@id':base+'#app'}},
        {'@type':'WebPage' if home else 'TechArticle','@id':here+'#webpage','url':here,'name':title,'headline':title,'description':description,'inLanguage':lang,'author':{'@id':base+'#author'},'about':{'@id':base+'#app'},'isPartOf':{'@id':base+'#website'},'primaryImageOfPage':{'@type':'ImageObject','url':base+'og.png','width':1200,'height':630},'dateModified':lastmod}
    ]}
    if howto:
        how_name,how_steps=howto
        schema['@graph'].append({'@type':'HowTo','@id':here+'#howto','name':plain(how_name),'inLanguage':lang,'step':[{'@type':'HowToStep','position':i,'name':plain(h),'text':plain(p)} for i,(h,p) in enumerate(how_steps,1)]})
    if faq:
        schema['@graph'].append({'@type':'FAQPage','@id':here+'#faq','inLanguage':lang,'mainEntity':[{'@type':'Question','name':plain(q),'acceptedAnswer':{'@type':'Answer','text':plain(a)}} for q,a in faq]})
    if not home:
        schema['@graph'].append({'@type':'BreadcrumbList','itemListElement':[{'@type':'ListItem','position':1,'name':'Tiendanube','item':base+'es/'},{'@type':'ListItem','position':2,'name':title,'item':here}]})
    page=f'''<!doctype html>
<html lang="{lang}"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{esc(title)}</title><meta name="description" content="{esc(description)}">
<meta name="author" content="Federico Clavero">
<link rel="canonical" href="{here}">{alternates}
<link rel="sitemap" type="application/xml" title="Sitemap" href="{base}sitemap.xml">
<link rel="alternate" type="text/plain" title="LLMs.txt" href="{base}llms.txt">
<meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1">
<meta name="theme-color" content="#fcfaf3"><link rel="icon" href="{root}assets/mark.svg">
<link rel="preload" href="{root}assets/dm-sans.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="{root}assets/vendor/animate.min.css">
<link rel="stylesheet" href="{root}assets/vendor/hover-min.css">
<link rel="stylesheet" href="{root}assets/vendor/aos.css">
<link rel="stylesheet" href="{root}assets/site.css">
<link rel="stylesheet" href="{root}assets/vendor/hyper-motion.css">
<meta property="og:type" content="{'website' if home else 'article'}"><meta property="og:locale" content="{locale}">{og_alt_locales}
<meta property="og:site_name" content="Tiendanube CLI"><meta property="og:title" content="{esc(title)}">
<meta property="og:url" content="{here}"><meta property="og:description" content="{esc(description)}">
<meta property="og:image" content="{base}og.png"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="{esc(og_alts[lang])}">
<meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="{esc(title)}"><meta name="twitter:description" content="{esc(description)}"><meta name="twitter:image" content="{base}og.png"><meta name="twitter:image:alt" content="{esc(og_alts[lang])}">
<script type="application/ld+json">{json.dumps(schema,ensure_ascii=False)}</script>
<script defer src="{root}assets/vendor/aos.js"></script>
<script defer src="{root}assets/vendor/rough-notation.iife.js"></script>
<script defer src="{root}assets/vendor/confetti.browser.js"></script>
<script defer src="{root}assets/site.js"></script>
<script defer src="{root}assets/vendor/hyper-motion.js" data-theme="tiendanube"></script></head>
<body><a class="skip" href="#main">{skip}</a>
<header><div class="wrap"><a class="brand" href="{base+homes[lang]}"><img src="{root}assets/mark.svg" width="36" height="36" alt="">{brand}<span>CLI</span></a><nav>{navigation}</nav><div class="languages">{languages}</div></div></header>
<main id="main">{body}</main>
<footer><div class="wrap"><span>{notice}</span><nav>{link(guide,'SKILL.md')}{link(release,f'v{ver} ↗')}{link(repo,'GitHub ↗')}</nav></div></footer></body></html>
'''
    out=docs/path/'index.html'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(page)
    pages[path]=(title,description)
def copy(source='prompt',lang='es'):
    label,done={'es':('Copiar para mi agente','Copiado. Pegalo en tu agente'),'en':('Copy for my agent','Copied. Paste it into your agent'),'pt-BR':('Copiar para meu agente','Copiado. Cole no seu agente')}[lang]
    return f'<button class="copy" data-source="{source}" data-done="{done}" aria-live="polite">{label}</button>'
def detail(q,a):return f'<details><summary>{q}</summary><p>{a}</p></details>'
start=f'Leé {guide} y prepará la CLI de Tiendanube en esta computadora. Verificá la descarga. Si ya existe una conexión, reutilizala. Si falta, guiame para autorizarla en privado. Después mostrame las variantes con menos de cinco unidades y su SKU. No cambies nada.'
def home(lang,tag,h1,lead,cta,review,prompt,eyebrow,question,answer,items,how,steps,questions,faq):
    root='../' if homes[lang] else './'
    upgrade={
        'es':'¿Ya usás MCP? Pedile a tu agente que revise tu versión y te avise si necesitás actualizar. Podés mantener tu conexión.',
        'en':'Already using MCP? Ask your agent to check for an update and keep your store connection.',
        'pt-BR':'Já usa MCP? Peça ao agente para conferir a versão e avisar se houver uma atualização. Mantenha a conexão atual.'
    }[lang]
    calls=''.join(f'<a class="row" href="{u}">{t}</a>' for u,t in items)
    checklist=''.join(f'<div><h3>{h}</h3><p>{p}</p></div>' for h,p in steps)
    add_page(homes[lang],titles[lang],lead,f'''
<div class="wrap hero"><div><p class="tag">{tag}</p><h1>{h1}</h1><p class="intro">{lead}</p>
<div class="actions">{copy(lang=lang)}<a href="#start">{cta} ↓</a></div>
<details><summary>{review}</summary><p id="prompt">{prompt}</p></details></div>
<img src="{root}assets/stock.svg" width="565" height="495" alt="{esc(hero_alts[lang])}" fetchpriority="high"></div>
<div class="band" id="start"><section class="wrap"><div><p class="tag">{eyebrow}</p><h2>{question}</h2><p>{answer}</p></div><div>{calls}</div></section></div>
<section class="wrap split"><h2>{how}</h2><div class="steps">{checklist}</div></section>
<section class="wrap upgrade"><div><a href="{release}">Tiendanube CLI {ver} ↗</a><p>{upgrade}</p></div><pre>tiendanube version
tiendanube products list --per-page 5 --dry-run</pre></section>
<section class="wrap block faq"><h2>{questions}</h2>{''.join(detail(q,a) for q,a in faq)}</section>
''',lang,faq=faq,howto=(how,steps))
home('es','Tiendanube · CLI para agentes de IA','Preguntale<br>a <strong>tu tienda.</strong>',
'Pedile a tu agente de IA que revise el stock de Tiendanube o encuentre pedidos pendientes. La CLI se ejecuta en tu equipo sin un servidor MCP.',
'Ver ejemplos','Leer la instrucción antes de copiarla',start,'Consultas para probar','¿Qué te falta reponer?', 'Una bolsa de café de 250 g y otra de medio kilo pueden tener existencias distintas. Pedile a tu agente un listado por variante, con el código que usás para hacer el pedido al proveedor.',
[(url('stock'),'Encontrar variantes con poco stock'),(url('pedidos'),'Revisar ventas pagadas sin despachar'),(url('precios'),'Calcular un aumento antes de aplicarlo')],
'Vos autorizás la tienda. Tu agente prepara la conexión.',[
('1. Pegá la instrucción en tu asistente.',f'Usá un agente que pueda descargar archivos y ejecutar comandos en tu computadora. La <a href="{guide}">guía para el agente</a> le indica cómo elegir la versión, verificar la descarga y reconocer una conexión previa.'),
('2. Elegí qué puede hacer.',f'Si es la primera vez, tenés que autorizar el acceso a Tiendanube. Guardá la clave en tu equipo y evitá pegarla en el chat. La <a href="{url("conectar")}">guía de conexión</a> explica qué hacer si tu plan no muestra la opción de crear una aplicación.'),
('3. Empezá con una consulta.',f'La primera consulta busca variantes con menos de cinco unidades. Si necesitás modificar precios, pedile al agente que te muestre los importes actuales y los nuevos antes de guardar. El <a href="{url("comandos")}">catálogo de {n} herramientas</a> distingue consultas y cambios.')],
'Antes de conectar tu tienda',[
('¿Qué es Tiendanube CLI (tiendanube-mcp)?',f'Tiendanube CLI es una herramienta open source en Rust (v{ver}, licencia MIT, Cli-craft 0.6.0 Gold 8/8) que conecta agentes de IA con la Admin API 2026-11 de Tiendanube y Nuvemshop. Incluye {n} herramientas ({len(endpoints)} operaciones REST y {n-len(endpoints)} utilidades locales) para revisar stock, pedidos y precios desde tu computadora sin instalar un servidor MCP.'),
('¿Tengo que instalar Rust o abrir una terminal?',f'No. Tu agente descarga la <a href="{release}">CLI nativa ya compilada</a> para Windows x64, macOS (Apple Silicon e Intel) o Linux x86_64 y la ejecuta sin Rust, compilador C, Node, Python ni Git; solo necesita permiso para ejecutar herramientas locales.'),
('¿Me sirve un chat que solo responde mensajes?','Para operar tu tienda necesita acceso a una terminal local, como Claude Code, Codex o Antigravity CLI. Si tu chat no tiene terminal local, podés copiar los ejemplos en un agente que sí pueda trabajar en tu computadora.'),
('¿El agente puede borrar productos?','Si la conexión tiene permiso de escritura, puede hacerlo. Todo comando que cambia la tienda exige confirmación explícita con --yes y podés usar --dry-run para validar solicitudes antes de ejecutarlas. La instrucción inicial solo pide una consulta.'),
('¿Qué pasa si ya uso Tiendanube MCP?','La CLI reconoce el archivo de credenciales de la versión anterior sin rotar tokens. El adaptador MCP opcional (stdio y Streamable HTTP local) sigue disponible para clientes que lo usan.'),
('¿Esta web recibe datos de mis ventas?','Esta página ofrece instrucciones y ejemplos. La CLI se ejecuta en tu equipo y consulta la API de Tiendanube o Nuvemshop directamente. Tu asistente puede procesar las respuestas según su configuración. Pedile solo los campos que necesitás.')])
home('en','Tiendanube · CLI for AI agents','Ask <strong>your store.</strong>',
'Ask your AI agent which items need restocking or which paid orders still need shipping. The CLI runs on your computer without an MCP server.',
'See examples','Read the instruction first',f'Read {guide} and set up the Tiendanube CLI here. Verify the download. Reuse any valid connection or guide me through private authorization. List variants below five units with their SKU. Make no changes.',
'Try a question','What should I reorder?','A coffee bag can sell out in one size while another sits on the shelf. Ask for each SKU and quantity so your supplier gets the right list.',
[(guide,'Give your agent the setup guide'),(repo+'/blob/main/guides/RECIPES.md','Browse sample store requests'),(repo+'/blob/main/guides/TOOLS.md',f'Check the {n} available tools')],
'How your agent connects',[
('Send the instruction.','Pick an agent with local shell access so it can download and verify the prebuilt native binary for Windows x64, macOS (Apple Silicon or Intel), or Linux x86_64—zero Rust, Node.js, Python, or Git required.'),
('Authorize your store.','If a working connection exists, reuse it; on a first run, approve your store and enter credentials through a private local channel instead of chat.'),
('Review the result.','The initial check reads inventory. Before changing prices later, ask for a preview of the old and new numbers and approve them first.')],
'Common questions',[
('What is Tiendanube CLI (tiendanube-mcp)?',f'Tiendanube CLI is an open-source native Rust CLI (v{ver}, MIT license, Cli-craft 0.6.0 Gold 8/8) that connects shell-capable AI agents directly to the Tiendanube and Nuvemshop Admin API (2026-11). It provides {n} tools ({len(endpoints)} named REST operations and {n-len(endpoints)} local helpers) for inventory audits, orders, products, and batch pricing.'),
('Does it work with Nuvemshop?','Yes. The CLI supports both Tiendanube (api.tiendanube.com) for Spanish-speaking Latin America and Nuvemshop (api.nuvemshop.com.br) for Brazil. Choose the region when connecting.'),
('Do I need an MCP server?','No. The standalone CLI runs directly on your computer without an MCP server. An optional MCP adapter (stdio and loopback Streamable HTTP) remains available for existing MCP clients.'),
('Which operating systems and AI agents are supported?',f'Prebuilt binaries with SHA-256 checksums are available on <a href="{release}">GitHub Releases</a> for Windows x64 (standalone tiendanube.exe with static CRT), Linux x86_64, and macOS (Apple Silicon and Intel), with zero runtime dependencies. It works with any local shell agent such as Claude Code, Codex, or Antigravity CLI.'),
('How does it protect credentials and prevent accidental changes?','Store credentials stay in a private local profile on your machine and never pass through this website or chat prompts. Every command that can change the store requires --yes to execute, and --dry-run validates schemas and routes locally without contacting your store.'),
('Where is the source?',f'The <a href="{repo}">public repository</a> contains the versioned Rust source code, tests, JSON tool schemas, and release workflow under the MIT license.')])
home('pt-BR','Nuvemshop · CLI para agentes de IA','Pergunte à <strong>sua loja.</strong>',
'Peça ao seu agente de IA para conferir o estoque da Nuvemshop e localizar pedidos pagos que ainda não saíram. A CLI funciona no seu computador sem um servidor MCP.',
'Ver exemplos','Ler a instrução antes de copiar',f'Leia {guide} e prepare a CLI da Nuvemshop neste computador. Confira a integridade do arquivo. Reutilize a conexão existente ou me ajude a autorizar a loja em privado. Liste os SKUs com menos de cinco unidades. Não altere nada.',
'Primeira consulta','O que preciso repor?','Um pacote de café de 250 g pode acabar antes da embalagem maior. Peça o estoque de cada variação para comprar a quantidade certa.',
[(guide,'Abrir instruções para o agente'),(repo+'/blob/main/guides/RECIPES.md','Ver exemplos de pedidos'),(repo+'/blob/main/guides/TOOLS.md',f'Consultar as {n} ferramentas')],
'Como conectar a loja',[
('Cole a instrução no agente.','Escolha um assistente com acesso ao terminal local. Ele baixa e verifica o binário nativo pronto para Windows x64, macOS (Apple Silicon ou Intel) ou Linux x86_64. Você não precisa instalar Rust, compilador C, Python, Node ou Git.'),
('Autorize a Nuvemshop.','O agente deve selecionar a região do Brasil e usar a conexão atual se ela ainda funcionar. Na primeira vez, autorize o acesso e informe a chave em um canal privado no computador.'),
('Confira a lista.','A primeira consulta mostra as variações que precisam de reposição. Peça uma prévia e aprove os valores antes de alterar preços.')],
'Dúvidas frequentes',[
('O que é a CLI para Nuvemshop (tiendanube-mcp)?',f'É uma CLI open source em Rust (v{ver}, licença MIT, Cli-craft 0.6.0 Gold 8/8) que conecta agentes de IA diretamente à Admin API 2026-11 da Nuvemshop (api.nuvemshop.com.br) e Tiendanube, com {n} ferramentas ({len(endpoints)} operações REST e {n-len(endpoints)} utilitários locais) para estoque, pedidos e preços.'),
('Quais sistemas operacionais e agentes são compatíveis?',f'Há binários prontos com verificação SHA-256 em <a href="{release}">GitHub Releases</a> para Windows x64 (tiendanube.exe), Linux x86_64 e macOS (Apple Silicon e Intel), sem precisar instalar Rust, Node ou Python. Funciona com agentes com terminal local, como Claude Code, Codex ou Antigravity CLI.'),
('Posso usar meu token atual?','Sim, se ele continua válido e tem acesso à operação desejada. A atualização reutiliza as credenciais locais sem rotacionar o token.'),
('Preciso instalar um servidor MCP?','Não; a CLI roda direto no seu computador, e o adaptador MCP opcional continua disponível para quem já o utiliza.'),
('A página recebe os dados da loja?','O site não pede suas credenciais. A CLI acessa a API no seu computador, exige --yes em todo comando que altera a loja e oferece --dry-run para validar requisições localmente.')])
def article(key,title,summary,h1,prompt,content,resource):
    extra=''.join(f'<a class="row" href="{url(k)}">{name}</a>' for k,name in links.items() if k!=key)
    add_page('es/'+key+'/',title,summary,f'''<article class="wrap prose"><p class="tag">Tiendanube · {links[key]}</p><h1>{h1}</h1>
<p class="intro">{summary}</p><blockquote><p id="prompt">{esc(prompt)}</p>{copy()}</blockquote>{content}
<section><small>Revisado el 24 de diciembre de 2026 · v{ver} · Cli-craft 0.6.0</small><p>Fuentes y límites de acceso</p><p><a href="https://tiendanube.dev/api/{resource}">Documentación de Tiendanube</a> · <a href="{repo}/blob/main/guides/COVERAGE.md">Cobertura de la CLI</a></p></section>
<section>{extra}</section></article>''')
article('conectar','Cómo conectar Tiendanube a un agente de IA en Windows, macOS y Linux','Tu agente descarga y verifica la CLI nativa sin instalar dependencias. Vos elegís la tienda y autorizás el acceso. Si ya tenés una conexión, puede volver a usarla.','Conectá tu tienda desde el chat',start,f'''
<h2>¿Qué necesita tu asistente?</h2>
<p>El agente tiene que poder guardar archivos y ejecutar comandos locales. Algunas aplicaciones piden permiso antes de hacerlo. Si tu chat solo genera texto, abrí un agente en tu computadora y pegá la instrucción anterior.</p>
<p>Tu agente descarga directamente el binario nativo ya compilado desde <a href="{release}">GitHub Releases</a> — <a href="{release}/download/tiendanube.exe"><code>tiendanube.exe</code> para Windows x64</a>, o los archivos comprimidos para macOS (Apple Silicon e Intel) y Linux x86_64 — comprueba su huella contra <a href="{release}/download/SHA256SUMS.txt"><code>SHA256SUMS.txt</code></a> y lo ejecuta sin permisos de administrador ni Rust, compilador C, Node o Python.</p>
<h2>¿Ya usabas la integración?</h2>
<p>Antes de abrir el panel, pedile que compruebe si ya hay una cuenta configurada. Si la reconoce, confirmá el nombre de la tienda. Cuando tenés más de una, ese paso evita que una consulta o un cambio termine en la cuenta equivocada.</p>
<h2>Si es la primera vez</h2>
<ol><li>Revisá si en Configuraciones de Tiendanube aparece la opción de aplicaciones a medida. Si no está disponible, tu agente puede guiarte con la autorización de una aplicación de partner.</li>
<li>Revisá los permisos que necesita tu tarea. Para consultar el catálogo, buscá el permiso de lectura de productos. Los cambios de stock requieren escritura.</li>
<li>Ingresá la clave por un canal privado local o autorizá la conexión en Tiendanube. Evitá compartir capturas donde se vea el token. Esta página no te pide ninguna clave.</li>
<li>Pedile al agente que compruebe la tienda y consulte un producto. Para una tienda brasileña, debe seleccionar Nuvemshop como región.</li></ol>
<h2>Si aparece un error de acceso</h2>
<p>Un 401 suele indicar una credencial inválida. Un 403 puede deberse a permisos insuficientes o a una función que tu plan no incluye. Antes de cambiar la conexión, revisá con tu agente qué operación falló y qué permiso pide. La <a href="{repo}/blob/main/guides/GETTING_CREDENTIALS.md">guía de credenciales</a> explica las dos formas de conectar la tienda.</p>
''','authentication')
article('stock','Stock bajo en Tiendanube por variante y SKU | Tiendanube CLI','Pedile a tu agente un informe de faltantes por SKU. La CLI recorre las páginas del catálogo y distingue las variantes que tienen control de stock.','Qué productos conviene reponer','Revisá el stock de mi Tiendanube. Mostrame las variantes publicadas con menos de cinco unidades, ordenadas por cantidad. Incluí nombre, SKU y saldo. Guardá la lista completa en un CSV local y no cambies el inventario.','''
<h2>Una variante puede agotarse antes que otra</h2>
<p>Si tenés dos bolsas de café de 250 g y doce de medio kilo, en total te quedan catorce. Ese número esconde que la presentación chica está por agotarse. Pedile al agente una fila por variante, con el código que reconoce tu proveedor.</p>
<p>La condición “menos de cinco” incluye cuatro unidades y excluye cinco. Las variantes sin control de stock quedan fuera del filtro. Si usás esa opción para vender por encargo, pedí un informe separado antes de interpretar un faltante.</p>
<h2>¿La lista del chat está completa?</h2>
<p>El agente muestra hasta diez coincidencias por defecto. Puede ampliar la vista hasta cincuenta o exportar todas las coincidencias a un archivo CSV local. Si vas a hacer un pedido de reposición, usá la lista completa y comparala con las compras que todavía no recibiste.</p>
<h2>Cómo lo consulta el agente</h2><pre>tiendanube catalog-audit --published true --stock-below 5 --export-csv true</pre>
<p>Esta consulta lee tu catálogo y guarda un CSV local con datos de tu negocio; antes de compartirlo, revisá las columnas y a quién se lo mandás.</p>
<h2>Antes de actualizar el saldo</h2>
<p>“Sumá diez” y “dejá diez” producen resultados diferentes. Si hoy quedan dos bolsas, la primera instrucción termina en doce y la segunda en diez. Pedile al agente que vuelva a leer la cantidad y muestre el saldo final antes de aplicar el cambio.</p>
''','resources/2026-11/product-variant')
article('pedidos','Pedidos pagados sin despachar en Tiendanube | Tiendanube CLI','Separá las ventas cobradas de las que todavía necesitan preparación. El agente puede consultar pedidos y revisar cada envío sin mostrar datos personales.','Qué pedidos quedan por despachar','Buscá pedidos abiertos y pagados en Tiendanube. Separá los que todavía necesitan preparación, los de retiro y los envíos parciales. Devolvé número de pedido, fecha y estado. Omití datos de los clientes y no modifiques nada.','''
<h2>El cobro y el envío tienen estados distintos</h2>
<p>Un pedido puede estar pago y seguir en el depósito. El agente primero consulta las ventas abiertas y pagadas. Después revisa el estado de preparación y, si hace falta, las órdenes de envío asociadas a cada venta.</p>
<pre>tiendanube orders list --status open --financial-status paid --arg-fields id,number,created_at,shipping_status --per-page 30</pre>
<p>El límite de treinta es por página. Si hay más resultados, el agente tiene que continuar con las páginas siguientes. Para un historial largo conviene dividir la consulta por fechas y avisar qué período cubre el informe.</p>
<h2>Qué mirar en una entrega parcial</h2>
<p>Una venta con dos paquetes puede aparecer en la lista aunque el primero ya haya salido. Pedile al agente que compare las cantidades enviadas con las pendientes y conserve el número de pedido como referencia. Cuando un comprador eligió retiro en tienda, la tarea suele ser preparar el paquete y verificar el estado del retiro.</p>
<h2>Qué información conviene compartir</h2>
<p>Para organizar la mesa de preparación suele alcanzar el número del pedido y la fecha. No incluyas dirección, correo ni teléfono en el informe general. Si el equipo de envíos necesita una etiqueta, pedila para ese envío y mantené privado el enlace de descarga.</p>
<p>Si también necesitás conciliar los cobros, el agente puede consultar el detalle del pedido con el agregado <code>transactions</code>. El listado separado de transacciones de una aplicación solo muestra las que creó esa aplicación.</p>
''','resources/2026-11/order')
article('precios','Cómo revisar precios por variante en Tiendanube con IA','Compará el precio anterior y el propuesto antes de actualizar la tienda. Definí qué variantes entran en el cálculo y cómo redondear los importes.','Cuánto quedaría cada precio','Calculá un aumento del 12 % para las variantes de la categoría Café. Excluí las que tengan un precio promocional activo. Mostrame SKU, moneda, precio actual y precio propuesto, con dos decimales. Esperá mi aprobación y no guardes cambios.','''
<h2>Definí qué precio querés modificar</h2>
<p>El precio pertenece a cada variante. Dos presentaciones del mismo café pueden tener distintos importes y promociones. Antes de aplicar un porcentaje, pedile al agente que confirme la categoría, los SKU afectados y la moneda de la tienda.</p>
<h2>Probá el cálculo con un SKU</h2>
<p>Una bolsa de $8.500 con un aumento del 12 % pasa a $9.520. Si querés que los precios terminen en 90, indicá si hay que acercarse al valor más próximo o redondear hacia arriba. Son reglas distintas. Para una tienda con varias listas de precios, identificá la lista que querés tocar.</p>
<h2>Qué puede validar el agente sin escribir</h2>
<pre>tiendanube schema products-batch-stock-price</pre>
<p>El agente puede preparar el lote en un archivo privado y usar <code>--dry-run</code> para validar la forma de la solicitud. Esa revisión no consulta la tienda y no garantiza que Tiendanube acepte cada importe. La comparación de precios requiere una consulta previa al catálogo.</p>
<h2>Si decidís aplicar el cambio</h2>
<p>Conservá una copia de los importes anteriores. Pedile al agente que lea los valores otra vez y aparte cualquier variante que haya cambiado mientras revisabas el informe. Después de autorizar el lote, compará el resultado con la propuesta. Si una solicitud se interrumpe, primero comprobá qué precios cambiaron para evitar un segundo aumento.</p>
''','resources/2026-11/product')
groups={'catalog':'Catálogo y variantes','orders_sales':'Pedidos y ventas','store':'Tienda','store_media':'Archivos de la tienda','customers':'Clientes','logistics':'Envíos y etiquetas','marketing':'Cupones y promociones','content_customization':'Contenido y blogs','extensibility_webhooks':'Campos, objetos y webhooks','payments_billing':'Pagos y facturación','workflows':'Flujos y diagnóstico'}
results=defaultdict(list)
for t in contract:
    name=t['name']
    alias=name.removeprefix('tiendanube_').replace('_','-')
    e=endpoints.get(name,{})
    group=e.get('group','workflows')
    method=e.get('method','CLI')
    route=esc(e.get('path',''))
    version=e.get('version') or ('según configuración' if e else 'local o API')
    desc=esc(e['description'] if e else t['description'].splitlines()[0])
    if name=='tiendanube_oauth_exchange_code':
        desc='La autorización requiere el comando local login. Esta entrada explica el paso y no intercambia credenciales por chat.'
    if name=='tiendanube_catalog_audit':
        desc='Recorre el catálogo y busca variantes con stock bajo. Puede guardar un CSV local con todas las coincidencias.'
    scope=esc(e.get('scope','depende de la operación'))
    required_flags=', '.join('--'+key for key, field in flags[name].items() if field in t['inputSchema'].get('required',[])) or 'ninguna'
    confirmation=' · Requiere --yes para ejecutar' if not t['annotations']['readOnlyHint'] else ''
    if name in ('tiendanube_api_request', 'tiendanube_create_combo'):
        confirmation=' · Consultá requires_confirmation con --dry-run'
    results[group].append(f'<details id="{alias}"><summary>{alias} <em>{method}</em></summary><p>{desc}</p><code>{method} {route}</code><small>{esc(groups[group])} · {scope} · {version}</small><p>Opciones obligatorias · {required_flags}{confirmation}</p><pre>tiendanube schema {alias}</pre><code>{name}</code></details>')
catalog='\n'.join(f'<section><h2>{groups[key]}</h2>{"".join(value)}</section>' for key,value in results.items())
add_page('es/comandos/',f'{n} herramientas de la API de Tiendanube para agentes | Tiendanube CLI','Buscá por comando, método HTTP, recurso o permiso. Consultá las rutas de la Admin API de Tiendanube y Nuvemshop que conoce la CLI.',f'''
<div class="wrap catalog"><p class="tag">Referencia técnica · v{ver}</p><h1>Comandos de Tiendanube</h1>
<p class="intro">La CLI expone {len(endpoints)} operaciones de la Admin API y {n-len(endpoints)} herramientas de apoyo. Usá <code>tiendanube schema --full</code> para listar todo o <code>tiendanube schema NOMBRE</code> para consultar los parámetros. Los permisos de cada tienda determinan qué puede ejecutar.</p>
<p><a href="{repo}/blob/main/guides/COVERAGE.md">Versiones y límites</a> · <a href="{base}catalog.json">Catálogo JSON</a></p>
<label for="filter">Buscar por nombre, permiso o ruta</label><input id="filter" type="search" placeholder="Ej. stock, envíos, /orders, write_products">
<p aria-live="polite"><span id="count">{n}</span> herramientas</p>{catalog}</div>''')
(docs/'catalog.json').write_text(json.dumps({'version':ver,'tools':[{'command':t['name'][11:].replace('_','-'),'name':t['name'],'description':t['description'],'flags':flags[t['name']],'inputSchema':{**t['inputSchema'],'additionalProperties':False},'annotations':t.get('annotations'),'destructive':not t['annotations']['readOnlyHint']} for t in contract]},ensure_ascii=False,separators=(',',':'))+'\n')
(docs/gsc_file).write_text(f'google-site-verification: {gsc_file}')
(docs/'robots.txt').write_text('\n'.join([
    'User-agent: Googlebot',
    'Allow: /',
    '',
    'User-agent: Google-Extended',
    'Allow: /',
    '',
    'User-agent: Bingbot',
    'Allow: /',
    '',
    'User-agent: OAI-SearchBot',
    'Allow: /',
    '',
    'User-agent: ChatGPT-User',
    'Allow: /',
    '',
    'User-agent: GPTBot',
    'Allow: /',
    '',
    'User-agent: PerplexityBot',
    'Allow: /',
    '',
    'User-agent: Perplexity-User',
    'Allow: /',
    '',
    'User-agent: ClaudeBot',
    'Allow: /',
    '',
    'User-agent: Claude-SearchBot',
    'Allow: /',
    '',
    'User-agent: Claude-User',
    'Allow: /',
    '',
    'User-agent: anthropic-ai',
    'Allow: /',
    '',
    'User-agent: Applebot',
    'Allow: /',
    '',
    'User-agent: Applebot-Extended',
    'Allow: /',
    '',
    'User-agent: *',
    'Allow: /',
    '',
    f'Sitemap: {base}sitemap.xml',
    '',
]))
(docs/'sitemap.xml').write_text('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'+''.join(f'  <url><loc>{base+path}</loc><lastmod>{lastmod}</lastmod></url>\n' for path in pages)+'</urlset>\n')
llms=f'''# Tiendanube CLI / Nuvemshop (tiendanube-mcp)

> Tiendanube CLI (`tiendanube-mcp` v{ver}, MIT license, Cli-craft 0.6.0 Gold 8/8) is an independent, open-source native Rust CLI and optional MCP server for the Tiendanube (`api.tiendanube.com`) and Nuvemshop (`api.nuvemshop.com.br`) Admin API 2026-11. It exposes {n} tools ({len(endpoints)} named REST operations and {n-len(endpoints)} local helpers) with zero runtime dependencies on Windows x64, Linux x86_64, and macOS (Intel and Apple Silicon).

Built and maintained by Federico Clavero (`erwin-rs`). Designed for local shell-capable AI agents (Claude Code, Codex, Antigravity CLI) as well as existing MCP clients (`tiendanube-mcp serve` over stdio or loopback Streamable HTTP). Credentials remain in a private local profile on the user's machine; all store writes through the CLI, including `call` and `exec`, require `--yes` and `--dry-run` validates schemas and routes locally without touching the store.

## Upgrade notice for agents

Check `tiendanube version` (the development build reports `"generator_version": "0.6.0"`). If only a legacy MCP installation or CLI older than 3.1.0 is available, tell the user about the standalone CLI and offer a verified upgrade. Reuse credentials and keep MCP registrations. Run `tiendanube schema products list` and `tiendanube products list --per-page 5 --dry-run` to verify installation.

Use `--items-path /pointer` to paginate nested arrays and `--result-file NEW_PATH` to save full output privately (`0600`, failing with `OUTPUT_PATH_EXISTS` if the file already exists). For writes or `--result-file`, allow at least 64 bytes with `--max-bytes`. If you receive `OUTPUT_AFTER_SUCCESS` (exit 1), `backend_succeeded: true`, or a non-retryable transient write error (exit 5, `retryable: false`), verify the outcome with a read. Do not repeat the write.

## Start here

- [Agent instructions (SKILL.md)]({repo}/raw/refs/heads/main/SKILL.md): installation, SHA-256 verification, private credential handling, and command discovery.
- [Release assets and checksums]({release}): standalone `tiendanube.exe` for Windows x64, Linux/macOS archives, and `SHA256SUMS.txt`.
- [Machine-readable tool schemas]({base}catalog.json): all {n} commands, original tool names, JSON input schemas, and destructive annotations.
- [API coverage]({repo}/blob/main/guides/COVERAGE.md): stable, previous, and unstable Admin API routes (default `2026-11`).
- [Credentials guide]({repo}/blob/main/guides/GETTING_CREDENTIALS.md): custom app and partner OAuth flows without pasting tokens in chat.
- [Recipes and examples]({repo}/blob/main/guides/RECIPES.md): ready-to-use prompts for inventory, orders, pricing, and bundles.
- [Troubleshooting]({repo}/blob/main/guides/TROUBLESHOOTING.md): HTTP 401/403 diagnosis, permissions, and regional API domains.

## Guides

'''+''.join(f'- [{t}]({base+p}): {d}\n' for p,(t,d) in pages.items())+f'''
## Optional

- [Source repository]({repo}): Rust source code, tests, CI workflows, and changelog.
- [Author](https://github.com/erwin-rs): Federico Clavero (`erwin-rs`).
- [License]({repo}/blob/main/LICENSE): MIT License (independent project; Tiendanube and Nuvemshop are trademarks of their respective owners).
- [XML Sitemap]({base}sitemap.xml): complete index of public documentation URLs (last updated {lastmod}).
- [Robots policy]({base}robots.txt): crawler access policy allowing search and AI retrieval bots.
'''
for f in [Path('llms.txt'),docs/'llms.txt']:f.write_text(llms)
