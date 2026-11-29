import { useEffect, useState } from "react";
import { getAddonStatus, installAddon, megabytes } from "../api.js";
import { PlayCard } from "./Home.jsx";

/**
 * The Breeze add-on: the app downloads it from Breeze, checks its size and
 * SHA-256, and hands the file to Minecraft, which imports it itself.
 */
export default function Addon() {
  const [status, setStatus] = useState(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState(null);

  useEffect(() => {
    getAddonStatus().then(setStatus).catch((e) => setError(e.message));
  }, []);

  const install = async () => {
    setBusy(true);
    setError("");
    setResult(null);
    try {
      setResult(await installAddon());
    } catch (e) {
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <section className="card">
        <h2>The Breeze add-on</h2>
        <p className="muted">
          Breeze UI changes the game's menus in every world, Realm and server. Breeze HUD works in worlds that turn it on.
        </p>
        {!status && !error && <p className="muted">Asking Breeze for the current version...</p>}
        {status && !status.available && <p className="muted">The Breeze add-on is not on the Breeze servers right now. Try again later.</p>}
        {status?.available && (
          <>
            <p className="facts">Version {status.version} · {megabytes(status.size)}</p>
            <button type="button" className="primary big" onClick={install} disabled={busy}>
              {busy ? "Downloading and checking..." : "Install the add-on"}
            </button>
          </>
        )}
        {error && <p className="error">{error}</p>}
        {result && result.handedOver && (
          <div className="ok">
            <p>Checked and handed to Minecraft. The game shows its import now.</p>
            <p className="muted small">
              When it finishes, open Settings, Global Resources in Minecraft and activate Breeze UI.
            </p>
          </div>
        )}
        {result && !result.handedOver && (
          <p className="error">
            {result.reason === "not_installed"
              ? "The add-on downloaded and passed its check, but Minecraft is not installed on this phone. Install Minecraft from Google Play, then try again."
              : "The add-on downloaded and passed its check, but Minecraft did not accept it. Update Minecraft and try again."}
          </p>
        )}
        {result && <p className="hash">SHA-256 {result.sha256}</p>}
      </section>
      <PlayCard />
    </>
  );
}
