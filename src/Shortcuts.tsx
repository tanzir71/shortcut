import { useState, useEffect, useRef } from "react"
import { invoke } from "@tauri-apps/api/core"
import {
  Badge,
  Icon,
  Kbd,
  Toggle,
  Recorder,
  files,
  fail,
  save,
  type Profile,
  type Data,
  type Entry,
  type Icons,
  type Route,
} from "./ui"

type Kind = "keys" | "text" | "open"
function Editor({
  app,
  index,
  finish,
}: {
  app: Profile
  index: number
  finish: (entry?: Entry | null) => void
}) {
  const initial = app.shortcuts[index]
  const [kind, mode] = useState<Kind>(
    initial?.open ? "open" : initial?.text ? "text" : "keys",
  )
  const [label, name] = useState(initial?.label || "")
  const [value, set] = useState(initial?.[kind] || "")
  const duplicate =
    kind === "keys" &&
    app.shortcuts.find((s, i) => i !== index && s.keys === value)
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => row.current?.scrollIntoView({ block: "nearest" }), [])
  return (
    <div className="editor" ref={row}>
      <div className="flex">
        <input
          className="grow"
          placeholder="Label"
          aria-label="Label"
          value={label}
          onChange={(e) => name(e.target.value)}
        />
        <select
          aria-label="Action"
          value={kind}
          onChange={(e) => {
            mode(e.target.value as Kind)
            set("")
          }}
        >
          <option value="keys">Press keys</option>
          <option value="text">Type text</option>
          <option value="open">Open</option>
        </select>
      </div>
      {kind === "keys" ? (
        <Recorder value={value} change={set} />
      ) : kind === "text" ? (
        <textarea
          placeholder="Type text"
          value={value}
          onChange={(e) => set(e.target.value)}
        />
      ) : (
        <div className="flex">
          <input
            className="grow"
            placeholder="File, folder or link"
            value={value}
            onChange={(e) => set(e.target.value)}
          />
          {["open", "folder"].map((action, i) => (
            <button
              className="outline"
              key={action}
              onClick={() =>
                files(action)
                  .then((p) => p && set(p))
                  .catch(fail)
              }
            >
              {i ? "Folder" : "File"}
            </button>
          ))}
        </div>
      )}
      {duplicate && (
        <small className="warning">
          <Icon name="triangle-alert" />
          {duplicate.label} already uses these keys in {app.name}
        </small>
      )}
      <div className="flex">
        {initial && (
          <button
            title="Remove"
            className="remove"
            onClick={() => finish(null)}
          >
            <Icon name="trash-2" />
          </button>
        )}
        <div className="grow" />
        <button onClick={() => finish()}>Cancel</button>
        <button
          disabled={!label.trim() || !value}
          className="primary"
          onClick={() => finish({ label, [kind]: value })}
        >
          Save
        </button>
      </div>
    </div>
  )
}
function Add({
  preset,
  close,
  add,
}: {
  preset?: Profile
  close: () => void
  add: (a: Profile) => void
}) {
  const [options, set] = useState<Profile[]>(preset ? [preset] : [])
  const [choice, choose] = useState(preset)
  useEffect(() => {
    invoke<Profile[]>("add_options")
      .then((v) => {
        set(preset ? [preset, ...v.filter((a) => a.id !== preset.id)] : v)
        if (!preset) choose(v[0])
      })
      .catch(fail)
  }, [preset])
  return (
    <div
      className="scrim"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close()
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") close()
      }}
    >
      <section role="dialog" aria-label="Add an app">
        <h1>Add an app</h1>
        <small>Open now and not in your list yet</small>
        <div className="card">
          {options.map((a) => (
            <button
              key={a.id}
              className="candidate"
              aria-pressed={choice?.id === a.id}
              onClick={() => choose(a)}
            >
              <Badge app={a} />
              {a.name}
              <code className="grow">{a.exe[0]}</code>
              {choice?.id === a.id && <Icon name="check" />}
            </button>
          ))}
        </div>
        <div className="flex">
          <button
            onClick={() =>
              files<Profile>("pick")
                .then((a) => {
                  if (a) {
                    set([a, ...options.filter((o) => o.id !== a.id)])
                    choose(a)
                  }
                })
                .catch(fail)
            }
          >
            Choose an .exe
          </button>
          <div className="grow" />
          <button className="outline" onClick={close}>
            Cancel
          </button>
          <button
            className="primary"
            disabled={!choice}
            onClick={() => choice && add(choice)}
          >
            Add {choice?.name}
          </button>
        </div>
      </section>
    </div>
  )
}
export function Shortcuts({
  data,
  icons,
  route,
}: {
  data: Data
  icons: Icons
  route: Route
}) {
  const [id, select] = useState(route.id || "windows"),
    [query, search] = useState(""),
    [expanded, expand] = useState(false)
  const [adding, add] = useState(false),
    [menu, more] = useState(false)
  const [editing, edit] = useState<number>()
  const [drag, setDrag] = useState(-1)
  const app = data.apps.find((a) => a.id === id) || data.apps[0],
    rows = app.shortcuts
  const custom = !data.defaults.includes(app.id)
  const list = useRef<HTMLDivElement>(null)
  const found = (a: Profile) =>
    a.id === "windows" || a.id in icons || !data.defaults.includes(a.id)
  const filtered = data.apps.filter((a) =>
    [a.name, ...a.aka].some((s) =>
      s.toLowerCase().includes(query.toLowerCase()),
    ),
  )
  const missing = filtered.filter((a) => !found(a))
  const sorted = (apps: Profile[]) =>
    apps.sort((a, b) =>
      a.id === "windows"
        ? -1
        : b.id === "windows"
          ? 1
          : a.name.localeCompare(b.name),
    )
  useEffect(() => {
    if (route.id) select(route.id)
    edit(route.row ?? undefined)
    add(!!route.add)
    more(false)
  }, [route])
  function change(a: Profile) {
    select(a.id)
    edit(undefined)
    more(false)
    list.current?.scrollTo(0, 0)
  }
  function item(a: Profile) {
    return (
      <button
        key={a.id}
        aria-pressed={app.id === a.id}
        onClick={() => change(a)}
      >
        <Badge app={a} icons={icons} />
        <span className="grow">{a.name}</span>
        <code>{a.shortcuts.length}</code>
      </button>
    )
  }
  function update(shortcuts: Entry[]) {
    save({ ...app, shortcuts })
      .then(() => edit(undefined))
      .catch(fail)
  }
  function move(from: number, to: number) {
    if (from < 0 || to < 0 || from === to || to >= rows.length) return
    const v = [...rows]
    v.splice(to, 0, ...v.splice(from, 1))
    update(v)
  }
  function row(entry: Entry | undefined, i: number) {
    if (editing === i)
      return (
        <Editor
          key={app.id + i}
          app={app}
          index={i}
          finish={(e) => {
            if (e === undefined) {
              edit(undefined)
              return
            }
            const v = [...rows]
            v.splice(i, 1, ...(e ? [e] : []))
            update(v)
          }}
        />
      )
    if (!entry) return null
    return (
      <button
        className="shortcut"
        key={i}
        draggable
        onClick={() => edit(i)}
        onDragStart={(e) => {
          setDrag(i)
          e.dataTransfer.setData("text/plain", String(i))
        }}
        onDragOver={(e) => e.preventDefault()}
        onDragEnd={() => setDrag(-1)}
        onDrop={(e) => {
          e.preventDefault()
          move(drag, i)
          setDrag(-1)
        }}
        onKeyDown={(e) => {
          if (e.altKey && ["ArrowUp", "ArrowDown"].includes(e.key)) {
            e.preventDefault()
            const target = i + (e.key === "ArrowUp" ? -1 : 1)
            move(i, target)
            list.current
              ?.querySelectorAll<HTMLButtonElement>("button.shortcut")
              [target]?.focus()
          }
        }}
      >
        <Icon name="grip-vertical" />
        <span className="grow">{entry.label}</span>
        {entry.keys ? (
          <Kbd keys={entry.keys} />
        ) : (
          <code>{entry.text || entry.open}</code>
        )}
      </button>
    )
  }
  const count = rows.length + Number(editing === rows.length)
  const rendered = Array.from({ length: count }, (_, i) => row(rows[i], i))
  const reset = () =>
    save(app, true)
      .then(() => {
        edit(undefined)
        more(false)
        if (custom) select("windows")
      })
      .catch(fail)
  return (
    <>
      <aside className="apps">
        <label>
          <Icon name="search" />
          <input
            placeholder="Find an app"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </label>
        <div className="scroll">
          {sorted(filtered.filter(found)).map(item)}
          {!!missing.length && (
            <button
              className="missing"
              aria-expanded={expanded || !!query}
              onClick={() => expand(!expanded)}
            >
              Not on this PC<code>{missing.length}</code>
            </button>
          )}
          {(expanded || query) && sorted(missing).map(item)}
        </div>
        <button className="add" onClick={() => add(true)}>
          <Icon name="plus" />
          Add app
        </button>
      </aside>
      <main className="shortcuts">
        <header>
          <Badge app={app} icons={icons} />
          <div className="grow">
            <h1>{app.name}</h1>
            <code>{app.exe.join(", ")}</code>
          </div>
          <button aria-label="More" onClick={() => more(!menu)}>
            <Icon name="ellipsis" />
          </button>
          {menu && (
            <div className="menu">
              <button onClick={reset}>
                {custom ? "Remove" : "Reset to defaults"}
              </button>
              <button
                onClick={() => {
                  more(false)
                  add(true)
                }}
              >
                Add app
              </button>
            </div>
          )}
          <Toggle
            label={app.name}
            value={app.enabled}
            change={(enabled) => save({ ...app, enabled }).catch(fail)}
          />
        </header>
        <div className="scroll" ref={list}>
          <h2>On hover</h2>
          <div className="card">{rendered.slice(0, 6)}</div>
          {count > 6 && (
            <>
              <h2>In the full list</h2>
              <div className="card">{rendered.slice(6)}</div>
            </>
          )}
        </div>
        <footer>
          <button className="primary" onClick={() => edit(rows.length)}>
            Add shortcut
          </button>
          {!custom && <button onClick={reset}>Reset to defaults</button>}
          <small>Drag to reorder</small>
        </footer>
      </main>
      {adding && (
        <Add
          preset={route.add}
          close={() => add(false)}
          add={(a) => {
            const existing = data.apps.find(
              (p) =>
                p.id === a.id ||
                p.exe.some((exe) => a.exe.includes(exe.toLowerCase())),
            )
            if (existing) {
              add(false)
              change(existing)
              return
            }
            save(a)
              .then(() => {
                add(false)
                change(a)
                edit(0)
              })
              .catch(fail)
          }}
        />
      )}
    </>
  )
}
