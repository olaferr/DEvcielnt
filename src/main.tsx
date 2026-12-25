import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./styles.css";

type Hit = { project_id: string; title: string; author: string; description: string; downloads: number };
const TABS = ["Graj", "Mody", "Shadery", "Zasoby", "News", "Serwery"] as const;
const KIND: Partial<Record<string, string>> = { Mody: "mod", Shadery: "shader", Zasoby: "resourcepack" };
type Video = { id: string; title: string; published: string };
const BOOST = ["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling"];
const button = "rounded-lg bg-violet-600 px-4 py-2 font-semibold hover:bg-violet-500 disabled:opacity-50 focus-visible:outline-2 focus-visible:outline-blue-400";
const field = "rounded-lg border border-white/10 bg-[#191b24] px-3 py-2";

function News() {
  const [videos, setVideos] = useState<Video[]>([]);
  const [message, setMessage] = useState("Ładuję filmy…");
  useEffect(() => {
    const load = () => invoke<Video[]>("latest_videos")
      .then(list => { setVideos(list); setMessage(""); })
      .catch(error => setMessage(`Nie udało się pobrać filmów: ${error}`));
    load();
    const timer = setInterval(load, 600_000);
    return () => clearInterval(timer);
  }, []);
  return <>
    <p role="status" className="mb-4">{message}</p>
    <div className="grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-5">
      {videos.map(v => (
        <article key={v.id}>
          <img className="aspect-video w-full rounded-lg object-cover" src={`https://i.ytimg.com/vi/${v.id}/mqdefault.jpg`} alt="" />
          <h3 className="mt-2 font-semibold">{v.title}</h3>
          <p className="mb-2 text-sm text-white/50">{new Date(v.published).toLocaleDateString("pl")}</p>
          <button className={button} onClick={() => invoke("watch", { id: v.id }).catch(e => setMessage(String(e)))}>Oglądaj na YouTube</button>
        </article>
      ))}
    </div>
  </>;
}

function App() {
  const [tab, setTab] = useState<(typeof TABS)[number]>("Graj");
  const [versions, setVersions] = useState<string[]>([]);
  const [game, setGame] = useState("");
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [ram, setRam] = useState(4);
  const [progress, setProgress] = useState<[number, number]>([0, 0]);

  async function run(message: string, task: () => Promise<string>) {
    setBusy(true);
    setStatus(message);
    try { setStatus(await task()); }
    catch (error) { setStatus(`Nie udało się: ${error}`); }
    finally { setBusy(false); }
  }

  const loadVersions = () => run("Pobieram listę wersji…", async () => {
    const list = await invoke<string[]>("list_versions");
    setVersions(list);
    setGame(list[0] ?? "");
    return "";
  });

  useEffect(() => {
    loadVersions();
    const stop = listen<[number, number]>("progress", e => setProgress(e.payload));
    return () => { stop.then(off => off()); };
  }, []);

  const install = () => run(`Instaluję ${game}…`, async () => {
    setProgress([0, 0]);
    const java = await invoke<number>("install_version", { id: game });
    return `Zainstalowano ${game}. Java ${java} została pobrana razem z grą.`;
  });

  const addMods = (projects: string[]) => run("Instaluję mody…", async () => {
    const files = new Set<string>();
    const failed: string[] = [];
    for (const project of projects) {
      try { (await invoke<string[]>("install_mod", { project, game, kind: KIND[tab] })).forEach(f => files.add(f)); }
      catch (error) { failed.push(String(error)); }
    }
    return [`Pobrane pliki: ${files.size}.`, ...failed].join(" ");
  });

  const search = () => run("Szukam…", async () => {
    const found = await invoke<Hit[]>("search_mods", { query, game, kind: KIND[tab] });
    setHits(found);
    return found.length ? "" : "Brak wyników. Spróbuj innej nazwy lub wersji.";
  });

  return (
    <div className="flex h-screen">
      <nav className="flex w-48 flex-col gap-1 bg-[#0c0d12] p-4">
        <h1 className="mb-4 text-xl font-bold">DevClient</h1>
        {TABS.map(t => (
          <button key={t} onClick={() => { setTab(t); setHits([]); setStatus(""); }} disabled={busy} className={`rounded-lg px-3 py-2 text-left ${tab === t ? "bg-violet-600/30" : "hover:bg-white/5"}`}>{t}</button>
        ))}
        <p className="mt-auto text-sm text-white/50">Wersja 0.1.0<br />Niezalogowany</p>
      </nav>
      <main className="flex-1 overflow-y-auto p-8">
        <label className="mr-3">Wersja Minecrafta</label>
        <select className={field} value={game} disabled={busy} onChange={e => { setGame(e.target.value); setHits([]); }}>
          {versions.map(v => <option key={v}>{v}</option>)}
        </select>
        {!versions.length && <button className={`${button} ml-3`} disabled={busy} onClick={loadVersions}>Pobierz ponownie</button>}
        <p role="status" className="my-4 min-h-6 text-blue-300">{status}</p>

        {tab === "Graj" && <>
          <label className="mb-4 block">Pamięć RAM: {ram} GB
            <input type="range" min={2} max={16} value={ram} onChange={e => setRam(Number(e.target.value))} className="block w-72 accent-violet-500" />
          </label>
          <div className="mb-4 flex flex-wrap gap-2">
            <button className={button} disabled={busy || !game} onClick={() => run("Przygotowuję profil…", async () => {
              await invoke("add_profile", { game, ram });
              return `Gotowe. Otwórz oficjalny Minecraft Launcher i wybierz „DevClient ${game}”.`;
            })}>Dodaj do oficjalnego launchera</button>
            <button className={button} disabled={busy || !game} onClick={() => run("Kopiuję…", async () => `Kopia zapisana w: ${await invoke<string>("backup_worlds", { game })}`)}>Zrób kopię światów</button>
          </div>
          <button className={`${button} px-12 py-4 text-lg`} disabled={busy || !game} onClick={install}>Pobierz pliki gry i Javę</button>
          {progress[1] > 0 && <progress className="mt-4 block w-full accent-violet-500" value={progress[0]} max={progress[1]} />}
          <p className="mt-4 text-white/60">Obsługiwane wersje: 1.19 i nowsze. Gra uruchamia się w oficjalnym launcherze, który loguje na konto. Zamknij go przed dodaniem profilu.</p>
        </>}

        {KIND[tab] && <>
          <div className="flex flex-wrap gap-2">
            <input className={field} aria-label="Szukana nazwa" placeholder="Szukana nazwa" value={query} onChange={e => setQuery(e.target.value)} onKeyDown={e => e.key === "Enter" && !busy && search()} />
            <button className={button} disabled={busy || !game} onClick={search}>Szukaj</button>
{tab === "Mody" && <button className={button} disabled={busy || !game} onClick={() => addMods(BOOST)}>Zainstaluj pakiet optymalizacji</button>}
          </div>
          <p className="mt-2 text-sm text-white/60">Pliki trafiają do instancji wybranej wersji. Shadery wymagają moda Iris. Efekt optymalizacji zależy od sprzętu.</p>
          <ul className="mt-4 divide-y divide-white/10">
            {hits.map(h => (
              <li key={h.project_id} className="flex items-center gap-4 py-3">
                <div className="flex-1">
                  <strong>{h.title}</strong> <span className="text-white/50">od {h.author}, pobrania: {h.downloads.toLocaleString("pl")}</span>
                  <p className="text-sm text-white/70">{h.description}</p>
                </div>
                <button className={button} disabled={busy} onClick={() => addMods([h.project_id])}>Zainstaluj</button>
              </li>
            ))}
          </ul>
        </>}

        {tab === "News" && <News />}

        {tab === "Serwery" && (
          <section className="max-w-md rounded-xl border border-violet-500/40 bg-[#191b24] p-6">
            <p className="text-sm text-amber-300">Serwer sponsorowany</p>
            <h2 className="text-2xl font-bold">BACKMC.FUN</h2>
            <p className="my-3">Adres: backmc.fun</p>
            <button className={button} onClick={() => run("", async () => { await navigator.clipboard.writeText("backmc.fun"); return "Skopiowano adres."; })}>Kopiuj IP</button>
          </section>
        )}
      </main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
