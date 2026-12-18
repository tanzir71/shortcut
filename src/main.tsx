import { useEffect, useState } from "react"
import { createRoot } from "react-dom/client"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import {
  Badge,
  Icon,
  Choices,
  Row,
  Toggle,
  ChangeKey,
  configure,
  files,
  fail,
  type Data,
  type Icons,
  type Route,
  type Settings,
} from "./ui"
import { Mouse } from "./Mouse"
import { Shortcuts } from "./Shortcuts"
import mark from "./assets/mark.svg"
import "./styles/tokens.css"
import "./styles/app.css"

const positions = ["Left", "Centre", "Right"]
function General({
  settings: s,
  startup,
}: {
  settings: Settings
  startup: boolean
}) {
  const set = (change: Partial<Settings>) => configure({ ...s, ...change })
  return (
    <main className="general scroll">
      <h1>General</h1>
      <h2>Where it sits</h2>
      <div className="positions">
        {positions.map((position) => (
          <button
            key={position}
            aria-pressed={s.position === position}
            onClick={() => set({ position })}
          >
            <span />
            {position}
          </button>
        ))}
      </div>
      <h2>How it opens</h2>
      <div className="card">
        <Row name="At rest, show">
          <Choices
            choices={["Line", "App name"]}
            value={s.appName ? "App name" : "Line"}
            change={(v) => set({ appName: v === "App name" })}
          />
        </Row>
        <Row name="Open on">
          <Choices
            choices={["Hover", "Click"]}
            value={s.click ? "Click" : "Hover"}
            change={(v) => set({ click: v === "Click" })}
          />
        </Row>
        <Row
          name="Wait before opening"
          help="Longer waits mean fewer accidental opens"
        >
          <select
            disabled={s.click}
            value={s.wait}
            onChange={(e) => set({ wait: Number(e.target.value) })}
          >
            {[0, 120, 250, 500].map((ms) => (
              <option value={ms} key={ms}>
                {ms} ms
              </option>
            ))}
          </select>
        </Row>
        <Row
          name="Open with the keyboard"
          help="Then press 1 to 6 to run a shortcut"
        >
          <ChangeKey value={s.hotkey} change={(hotkey) => set({ hotkey })} />
        </Row>
        <Row name="Display">
          <select
            value={Number(s.primary)}
            onChange={(e) => set({ primary: e.target.value === "1" })}
          >
            <option value="0">Follow the focused window</option>
            <option value="1">Primary only</option>
          </select>
        </Row>
        <Row name="Hide over full screen">
          <Toggle
            label="Hide over full screen"
            value={s.hideFull}
            change={(hideFull) => set({ hideFull })}
          />
        </Row>
      </div>
      <h2>This PC</h2>
      <div className="card">
        <Row name="Start with Windows">
          <Toggle
            label="Start with Windows"
            value={startup}
            change={(on) => invoke("startup", { on }).catch(fail)}
          />
        </Row>
        <Row name="Theme">
          <Choices
            choices={["System", "Light", "Dark"]}
            value={s.theme}
            change={(theme) => set({ theme })}
          />
        </Row>
        <Row name="Your shortcuts" help="%APPDATA%\Shortcut\shortcuts.json">
          <button onClick={() => files("data").catch(fail)}>Open folder</button>
          <button
            className="outline"
            onClick={() => files("import").catch(fail)}
          >
            Import
          </button>
          <button
            className="outline"
            onClick={() => files("export").catch(fail)}
          >
            Export
          </button>
        </Row>
      </div>
    </main>
  )
}
function First({ data, icons }: { data: Data; icons: Icons }) {
  const [position, set] = useState(data.settings.position)
  const [on, toggle] = useState(true)
  const apps = data.apps.filter((a) => a.id in icons)
  const n = apps.length
  const count =
    [
      "None",
      "One",
      "Two",
      "Three",
      "Four",
      "Five",
      "Six",
      "Seven",
      "Eight",
      "Nine",
      "Ten",
      "Eleven",
      "Twelve",
    ][n] ?? String(n)
  return (
    <main className="first">
      <img src={mark} width="32" height="32" alt="" />
      <h1>
        {count} of your apps {n === 1 ? "is" : "are"} ready
      </h1>
      <p>
        Their shortcuts are already filled in. You can change any of them later.
      </p>
      <div className="found">
        {apps.map((a) => (
          <span key={a.id}>
            <Badge app={a} icons={icons} />
            {a.name}
          </span>
        ))}
      </div>
      <div className="card">
        <Row name="Where it sits">
          <Choices choices={positions} value={position} change={set} />
        </Row>
        <Row name="Start with Windows">
          <Toggle label="Start with Windows" value={on} change={toggle} />
        </Row>
      </div>
      <div className="flex">
        <small className="grow">
          Hover the line at the bottom of your screen to try it
        </small>
        <button
          className="primary"
          onClick={() =>
            invoke("done", { on, position })
              .then(() => getCurrentWindow().close())
              .catch(fail)
          }
        >
          Done
        </button>
      </div>
    </main>
  )
}
function App() {
  const [data, set] = useState<Data>(),
    [icons, found] = useState<Icons>({}),
    [route, go] = useState<Route>({}),
    [error, warn] = useState("")
  useEffect(() => {
    window.addEventListener("problem", (e) => warn((e as CustomEvent).detail))
    const update = () => invoke<Data>("snapshot").then(set).catch(fail)
    async function start() {
      await listen("changed", update)
      await listen<Route>("navigate", (e) => go(e.payload))
      go((await invoke<Route>("navigation")) || {})
      await update()
      const detected = invoke<Icons>("installed").then(found).catch(fail)
      if (getCurrentWindow().label === "first-run") await detected
      await getCurrentWindow().show()
      await getCurrentWindow().setFocus()
    }
    start().catch(fail)
  }, [])
  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)")
    const apply = () => {
      const v = data?.settings.theme || "System"
      document.documentElement.dataset.theme =
        v === "System" ? (media.matches ? "dark" : "light") : v.toLowerCase()
    }
    apply()
    media.addEventListener("change", apply)
    return () => media.removeEventListener("change", apply)
  }, [data?.settings.theme])
  const page = route.page || "Shortcuts"
  return (
    <>
      {data &&
        (getCurrentWindow().label === "first-run" ? (
          <First data={data} icons={icons} />
        ) : (
          <>
            <nav>
              <div className="brand">
                <img src={mark} alt="" />
                Shortcut
              </div>
              {["Shortcuts", "Mouse", "General"].map((p) => (
                <button
                  key={p}
                  aria-pressed={page === p}
                  onClick={() => go({ page: p })}
                >
                  <Icon
                    name={
                      p === "Shortcuts"
                        ? "keyboard"
                        : p === "Mouse"
                          ? "mouse"
                          : "settings"
                    }
                  />
                  {p}
                </button>
              ))}
              <small>Version 1.0.0</small>
            </nav>
            {page === "Mouse" ? (
              <Mouse data={data} />
            ) : page === "General" ? (
              <General settings={data.settings} startup={data.startup} />
            ) : (
              <Shortcuts data={data} icons={icons} route={route} />
            )}
          </>
        ))}
      {error && (
        <button role="alert" className="error" onClick={() => warn("")}>
          {error}
          <Icon name="x" />
        </button>
      )}
    </>
  )
}
createRoot(document.getElementById("root")!).render(<App />)
