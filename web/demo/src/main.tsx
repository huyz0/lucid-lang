import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";
import { LucidViewer, type LucidDocument } from "@lucid-lang/react";

// Every model the checker's tests save, plus any document dropped on the page.
const docs = import.meta.glob<LucidDocument>("../../lucid-react/test/fixtures/*.json", { eager: true, import: "default" });
const builtIn = Object.entries(docs)
  .map(([path, doc]) => [path.split("/").pop()!.replace(".json", ""), doc] as const)
  .sort(([a], [b]) => a.localeCompare(b));
const FIRST = ["transfer", "request_reply", "crossing"];

function App() {
  const [extra, setExtra] = useState<[string, LucidDocument][]>([]);
  const all = [...extra, ...FIRST.map((n) => builtIn.find(([m]) => m === n)!), ...builtIn.filter(([n]) => !FIRST.includes(n))];
  const [name, setName] = useState(all[0][0]);
  const doc = all.find(([n]) => n === name)?.[1] ?? all[0][1];
  const load = async (file: File) => {
    const parsed = JSON.parse(await file.text()) as LucidDocument;
    setExtra((e) => [[file.name, parsed], ...e.filter(([n]) => n !== file.name)]);
    setName(file.name);
  };
  return (
    <div style={{ padding: 20, fontFamily: "'Liberation Sans', Arial, Helvetica, sans-serif" }}>
      <header style={{ display: "flex", gap: 12, alignItems: "center", marginBottom: 16, fontSize: 13, color: "#656d76" }}>
        <strong style={{ color: "#1f2328", fontSize: 15 }}>Lucid viewer</strong>
        <label>
          {"Model "}
          <select value={name} onChange={(e) => setName(e.target.value)}>
            {all.map(([n]) => (
              <option key={n}>{n}</option>
            ))}
          </select>
        </label>
        <label>
          {"or open the output of "}
          <code>lucid check --json</code>{" "}
          <input type="file" accept=".json,application/json" onChange={(e) => e.target.files?.[0] && load(e.target.files[0])} />
        </label>
      </header>
      <LucidViewer key={name} doc={doc} />
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
