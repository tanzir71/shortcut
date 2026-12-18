const sets = {
  windows: {
    name: "Windows",
    entries: [
      ["Open clipboard history", "Win V"],
      ["Screenshot a region", "Win Shift S"],
      ["Open emoji panel", "Win ."],
      ["Start voice typing", "Win H"],
      ["Show snap layouts", "Win Z"],
      ["New virtual desktop", "Win Ctrl D"],
      ["Next virtual desktop", "Win Ctrl Right"],
      ["Previous desktop", "Win Ctrl Left"],
      ["Move to right monitor", "Win Shift Right"],
      ["Open Task Manager", "Ctrl Shift Esc"],
      ["Open Quick Link menu", "Win X"],
      ["Open notifications", "Win N"],
    ],
  },
  excel: {
    name: "Excel",
    entries: [
      ["Toggle filters", "Ctrl Shift L"],
      ["Insert AutoSum", "Alt ="],
      ["Flash fill column", "Ctrl E"],
      ["Open paste special", "Ctrl Alt V"],
      ["Format cells", "Ctrl 1"],
      ["Insert today's date", "Ctrl ;"],
      ["Create table", "Ctrl T"],
      ["Toggle absolute refs", "F4"],
      ["Start new line in cell", "Alt Enter"],
      ["Show formulas", "Ctrl `"],
      ["Fill down", "Ctrl D"],
      ["Open quick analysis", "Ctrl Q"],
    ],
  },
  figma: {
    name: "Figma",
    entries: [
      ["Add auto layout", "Shift A"],
      ["Open actions menu", "Ctrl K"],
      ["Create component", "Ctrl Alt K"],
      ["Copy properties", "Ctrl Alt C"],
      ["Paste properties", "Ctrl Alt V"],
      ["Frame selection", "Ctrl Alt G"],
      ["Paste to replace", "Ctrl Shift R"],
      ["Zoom to selection", "Shift 2"],
      ["Detach instance", "Ctrl Alt B"],
      ["Rename layers", "Ctrl R"],
      ["Resize frame to fit", "Ctrl Alt Shift R"],
      ["Toggle Dev Mode", "Shift D"],
    ],
  },
  vscode: {
    name: "VS Code",
    entries: [
      ["Open command palette", "Ctrl Shift P"],
      ["Select next match", "Ctrl D"],
      ["Toggle terminal", "Ctrl `"],
      ["Show quick fixes", "Ctrl ."],
      ["Rename symbol", "F2"],
      ["Go to symbol in file", "Ctrl Shift O"],
      ["Go to file", "Ctrl P"],
      ["Format document", "Alt Shift F"],
      ["Peek definition", "Alt F12"],
      ["Select all matches", "Ctrl Shift L"],
      ["Split editor", "Ctrl \\"],
      ["Toggle Zen Mode", "Ctrl K, Z"],
    ],
  },
}
const scene = document.querySelector(".scene")
const hero = scene.querySelector(".panel")
const tabs = document.querySelectorAll("[data-app]")
const icon = (name) => '<i style="mask-image:url(assets/' + name + '.svg)"></i>'
function demo(panel, id) {
  let all = false,
    windows = false
  function render() {
    const app = sets[id],
      items = (windows ? sets.windows : app).entries
    const tile = ([label, key]) =>
      '<button class="tile">' +
      label +
      "<kbd>" +
      key +
      "</kbd>" +
      icon("check") +
      "</button>"
    const tab = (a, active) =>
      '<button class="tab ' +
      (active ? "selected" : "") +
      '" aria-pressed="' +
      active +
      '"><b>' +
      a.name[0] +
      "</b>" +
      a.name +
      "</button>"
    panel.innerHTML =
      '<div class="more grid" hidden>' +
      items.slice(6).map(tile).join("") +
      '</div><div class="grid">' +
      items.slice(0, 6).map(tile).join("") +
      '</div><div class="bar">' +
      tab(app, !windows) +
      tab(sets.windows, windows) +
      '<button class="all" aria-expanded="false">All ' +
      items.length +
      icon("chevron-up") +
      '</button><a href="#editing" aria-label="Edit">' +
      icon("pencil") +
      '</a><a href="#editing" aria-label="Settings">' +
      icon("settings") +
      "</a></div>"
    panel.querySelectorAll(".tab").forEach(
      (el, i) =>
        (el.onclick = () => {
          windows = !!i
          all = false
          render()
          panel.querySelectorAll(".tab")[i].focus({ preventScroll: true })
        }),
    )
    const toggle = panel.querySelector(".all")
    toggle.onclick = () => {
      all = !all
      panel.querySelector(".more").hidden = !all
      toggle.innerHTML = all
        ? "Fewer" + icon("chevron-down")
        : "All " + items.length + icon("chevron-up")
      toggle.setAttribute("aria-expanded", all)
    }
    panel.querySelectorAll(".tile").forEach(
      (el) =>
        (el.onclick = () => {
          el.classList.add("sent")
          clearTimeout(el.timer)
          el.timer = setTimeout(() => el.classList.remove("sent"), 600)
        }),
    )
  }
  render()
}
tabs.forEach(
  (tab) =>
    (tab.onclick = () => {
      const id = tab.dataset.app
      tabs.forEach((t) => t.setAttribute("aria-pressed", t === tab))
      const img = scene.querySelector("img")
      img.src = "assets/window-" + id + ".webp"
      img.alt = sets[id].name
      demo(hero, id)
    }),
)
demo(hero, "figma")
demo(document.querySelector(".drawing .panel"), "figma")

const line = document.querySelector("#line"),
  handle = line.querySelector("button"),
  panel = line.querySelector(".panel")
const pointer = matchMedia("(hover:hover) and (pointer:fine)")
let timer
function show(open) {
  clearTimeout(timer)
  handle.setAttribute("aria-expanded", open)
  panel.hidden = !open
}
function visibility() {
  line.hidden = !pointer.matches || scene.getBoundingClientRect().bottom >= 0
  if (line.hidden) show(false)
}
new IntersectionObserver(visibility).observe(scene)
pointer.addEventListener("change", visibility)
visibility()
line.onpointerenter = () => {
  clearTimeout(timer)
  timer = setTimeout(() => show(true), 120)
}
line.onpointerleave = () => {
  clearTimeout(timer)
  timer = setTimeout(() => {
    if (!line.matches(":focus-within")) show(false)
  }, 280)
}
line.onfocusin = () => show(true)
line.onfocusout = (e) => {
  if (!line.contains(e.relatedTarget)) show(false)
}
handle.onclick = () => show(true)
panel.onclick = () => show(false)
document.addEventListener("keydown", (e) => {
  if (
    line.hidden ||
    panel.hidden ||
    e.repeat ||
    e.ctrlKey ||
    e.metaKey ||
    e.altKey
  )
    return
  if (e.key === "Escape") {
    handle.focus()
    show(false)
    return
  }
  const link = [...panel.querySelectorAll("a")].find(
    (a) => a.dataset.key === e.key.toLowerCase(),
  )
  if (link) {
    e.preventDefault()
    link.click()
  }
})
