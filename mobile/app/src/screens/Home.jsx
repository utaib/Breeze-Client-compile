import { useEffect, useState } from "react";
import { gameInstalled, getChangelog, getNews, openGame, when } from "../api.js";

export function PlayCard() {
  const [installed, setInstalled] = useState(null);
  const [message, setMessage] = useState("");

  useEffect(() => {
    gameInstalled().then(setInstalled).catch(() => setInstalled(false));
  }, []);

  const play = async () => {
    setMessage("");
    try {
      const r = await openGame();
      if (!r.opened) {
        setInstalled(false);
        setMessage("Minecraft is not installed on this phone. Get it from Google Play, then come back.");
      }
    } catch (e) {
      setMessage(e.message);
    }
  };

  return (
    <section className="card play">
      <h2>Play</h2>
      {installed === false ? (
        <p className="muted">Minecraft is not installed on this phone. Get it from Google Play, then come back.</p>
      ) : (
        <button type="button" className="primary big" onClick={play} disabled={installed === null}>
          Open Minecraft
        </button>
      )}
      {message && installed !== false && <p className="error">{message}</p>}
    </section>
  );
}

function useList(load) {
  const [state, setState] = useState({ status: "loading", items: [] });
  useEffect(() => {
    load()
      .then((items) => setState({ status: "ready", items }))
      .catch((e) => setState({ status: "error", items: [], error: e.message }));
  }, [load]);
  return state;
}

export default function Home({ onGoToAddon }) {
  const news = useList(getNews);
  const changelog = useList(getChangelog);

  return (
    <>
      <PlayCard />
      <section className="card">
        <h2>The Breeze add-on</h2>
        <p className="muted">Breeze UI and Breeze HUD for Minecraft on your phone.</p>
        <button type="button" className="secondary" onClick={onGoToAddon}>Install or update</button>
      </section>

      <section className="card">
        <h2>News</h2>
        {news.status === "loading" && <p className="muted">Loading...</p>}
        {news.status === "error" && <p className="error">{news.error}</p>}
        {news.status === "ready" && news.items.length === 0 && <p className="muted">No news from the team right now.</p>}
        {news.items.map((n) => (
          <article key={n.id} className="item">
            <div className="meta">{[n.from, n.role].filter(Boolean).join(", ")} · {when(n.createdAt)}</div>
            <h3>{n.title}</h3>
            {n.body && <p>{n.body}</p>}
          </article>
        ))}
      </section>

      <section className="card">
        <h2>Changelog</h2>
        {changelog.status === "loading" && <p className="muted">Loading...</p>}
        {changelog.status === "error" && <p className="error">{changelog.error}</p>}
        {changelog.status === "ready" && changelog.items.length === 0 && <p className="muted">No release notes yet.</p>}
        {changelog.items.map((c) => (
          <article key={c.id} className="item">
            <div className="meta">{c.version ? `Version ${c.version}` : ""} {when(c.createdAt) && `· ${when(c.createdAt)}`}</div>
            <h3>{c.title}</h3>
            {Array.isArray(c.changes) && (
              <ul>
                {c.changes.slice(0, 12).map((ch, i) => (
                  <li key={i}>{typeof ch === "string" ? ch : ch?.text}</li>
                ))}
              </ul>
            )}
          </article>
        ))}
      </section>
    </>
  );
}
