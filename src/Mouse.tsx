import { useEffect, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import {
  type Data,
  type MouseOptions,
  Toggle,
  Row,
  ChangeKey,
  Icon,
  Recorder,
  Kbd,
  configure,
  fail,
} from "./ui"

const labels = [
  "Back",
  "Forward",
  "Middle click",
  "Tilt wheel left",
  "Tilt wheel right",
]
const actions = [
  "Normal",
  "Show shortcuts here",
  "Press keys",
  "Volume up",
  "Volume down",
  "Play or pause",
  "Do nothing",
]
function Drawing({ active }: { active: number }) {
  const cls = (n: number) => (active === n ? "on" : "")
  return (
    <svg viewBox="0 0 216 234" className="mouse-drawing" aria-hidden="true">
      <rect className="shell" x="63" y="33" width="110" height="184" rx="55" />
      <path d="M118 33v65" />
      <rect className={cls(2)} x="112" y="55" width="12" height="32" rx="6" />
      <rect className={cls(1)} x="59" y="95" width="7" height="28" rx="3.5" />
      <rect className={cls(0)} x="59" y="130" width="7" height="28" rx="3.5" />
      <text className={cls(2)} x="100" y="20">
        Middle
      </text>
      <text className={active >= 3 ? "on" : ""} x="138" y="74">
        Tilt
      </text>
      <text className={cls(1)} x="6" y="112">
        Forward
      </text>
      <text className={cls(0)} x="22" y="148">
        Back
      </text>
    </svg>
  )
}
export function Mouse({ data }: { data: Data }) {
  const { settings: s, apps } = data,
    m = s.mouse
  const [id, select] = useState("all"),
    [active, highlight] = useState(0),
    [adding, add] = useState(false)
  const [pressed, mark] = useState<number>()
  const [editing, edit] = useState<number>(),
    [draft, set] = useState("")
  const save = (change: Partial<MouseOptions>) =>
    configure({ ...s, mouse: { ...m, ...change } })
  const map = m.maps[id] || m.maps.all
  const mapped = apps.filter((a) => a.id !== "windows" && a.id in m.maps)
  const others = apps.filter((a) => a.id !== "windows" && !(a.id in m.maps))
  const change = (i: number, v: string) => {
    const values = [...map]
    values[i] = v
    edit(undefined)
    save({ maps: { ...m.maps, [id]: values } })
  }
  function switchApp(id: string) {
    select(id)
    edit(undefined)
    add(false)
  }
  useEffect(() => {
    const focus = () =>
      invoke("mouse_page", { focused: document.hasFocus() }).catch(fail)
    let timer: number
    const off = listen<number>("mouse-row", (e) => {
      highlight(e.payload)
      mark(e.payload)
      window.clearTimeout(timer)
      timer = window.setTimeout(() => mark(undefined), 600)
      document
        .getElementById("mouse-" + e.payload)
        ?.scrollIntoView({ block: "nearest" })
    })
    focus()
    window.addEventListener("focus", focus)
    window.addEventListener("blur", focus)
    return () => {
      window.clearTimeout(timer)
      off.then((f) => f())
      window.removeEventListener("focus", focus)
      window.removeEventListener("blur", focus)
      invoke("mouse_page", { focused: false }).catch(fail)
    }
  }, [])
  return (
    <main className="general scroll mouse">
      <div className="flex">
        <div className="grow">
          <h1>Mouse</h1>
          <small>
            Give the extra buttons a job. Left click, right click and scrolling
            stay as they are.
          </small>
        </div>
        <Toggle
          value={m.enabled}
          label="Mouse"
          change={(enabled) => save({ enabled })}
        />
      </div>
      <div className="mouse-layout">
        <Drawing active={active} />
        <div>
          <div className="choices">
            <button
              aria-pressed={id === "all"}
              onClick={() => switchApp("all")}
            >
              All apps
            </button>
            {mapped.map((a) => (
              <button
                key={a.id}
                aria-pressed={id === a.id}
                onClick={() => switchApp(a.id)}
              >
                {a.name}
              </button>
            ))}
            {!!others.length && (
              <button
                className="plain"
                title="Add app"
                onClick={() => add(!adding)}
              >
                <Icon name="plus" />
              </button>
            )}
            {id !== "all" && (
              <button
                className="plain"
                title="Remove"
                onClick={() => {
                  const maps = { ...m.maps }
                  delete maps[id]
                  save({ maps })
                  switchApp("all")
                }}
              >
                <Icon name="x" />
              </button>
            )}
            {adding && (
              <select
                autoFocus
                value=""
                aria-label="Add app"
                onChange={(e) => {
                  const value = e.target.value
                  if (value) {
                    save({ maps: { ...m.maps, [value]: [...m.maps.all] } })
                    switchApp(value)
                  }
                }}
              >
                <option value="">Add app</option>
                {others.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            )}
          </div>
          <div className="card">
            {labels.map((label, i) => {
              const keys = !actions.includes(map[i])
              return (
                <div
                  key={label}
                  id={"mouse-" + i}
                  className={pressed === i ? "highlight" : undefined}
                  onMouseEnter={() => highlight(i)}
                  onFocus={() => highlight(i)}
                >
                  <Row name={label}>
                    {keys && (
                      <button
                        onClick={() => {
                          edit(i)
                          set(map[i])
                        }}
                      >
                        <Kbd keys={map[i]} />
                      </button>
                    )}
                    <select
                      aria-label={label}
                      value={keys ? "Press keys" : map[i]}
                      onChange={(e) => {
                        const v = e.target.value
                        if (v === "Press keys") {
                          edit(i)
                          set("")
                        } else change(i, v)
                      }}
                    >
                      {actions.map((a) => (
                        <option key={a}>{a}</option>
                      ))}
                    </select>
                  </Row>
                  {editing === i && (
                    <div className="editor">
                      <Recorder value={draft} change={set} />
                      <div className="flex">
                        <div className="grow" />
                        <button onClick={() => edit(undefined)}>Cancel</button>
                        <button
                          className="primary"
                          disabled={!draft}
                          onClick={() => change(i, draft)}
                        >
                          Save
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              )
            })}
          </div>
          <small>Press a button on your mouse to jump to its row.</small>
        </div>
      </div>
      <div className="card">
        <Row
          name="Pause mouse buttons"
          help="Every button goes back to normal at once. Press again to resume."
        >
          <ChangeKey value={m.hotkey} change={(hotkey) => save({ hotkey })} />
        </Row>
      </div>
      <small className="flex">
        <Icon name="triangle-alert" />
        Some online games do not allow remapped buttons. Pause them, or turn
        this off for that app, before you play.
      </small>
    </main>
  )
}
