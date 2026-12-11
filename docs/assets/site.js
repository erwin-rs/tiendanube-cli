for (const button of document.querySelectorAll(".copy")) {
  const source = document.getElementById(button.dataset.source)
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(source.textContent.trim())
      button.textContent = button.dataset.done
    } catch {
      const details = source.closest("details")
      if (details) details.open = true
      const selection = getSelection()
      selection.selectAllChildren(source)
      button.textContent = "Ctrl+C / ⌘C"
    }
  })
}
const filter = document.querySelector("#filter")
if (filter) {
  const rows = [...document.querySelectorAll(".catalog details")]
  filter.addEventListener("input", () => {
    const words = filter.value.trim().toLowerCase().split(/\s+/)
    for (const el of rows) {
      const text = el.textContent.toLowerCase()
      el.hidden = !words.every(word => text.includes(word))
    }
    for (const group of document.querySelectorAll(".catalog section"))
      group.hidden = !group.querySelector("details:not([hidden])")
    document.querySelector("#count").textContent = rows.filter(el => !el.hidden).length
  })
}
