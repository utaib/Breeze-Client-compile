import { useEffect, useRef, useState } from "react";
import { megabytes, openPackSite, pickPack, sendPack } from "../api.js";

const KIND = {
  mcpack: "Pack",
  mcaddon: "Add-on",
  mcworld: "World",
  mctemplate: "World template",
};

/**
 * Packs the player brings: picked with Android's file picker, or opened with
 * Breeze from the browser or a file manager (App passes those in). The app
 * checks the file (a zip with a pack manifest or a world, within the size
 * caps), shows what it is, and hands it to Minecraft only when asked.
 */
export default function Packs({ checked, setChecked, incomingError }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState(null);
  const shownError = error || incomingError;
  const sendButton = useRef(null);

  // A newly checked pack's card is below the picker: bring its button into view.
  useEffect(() => {
    setResult(null);
    if (checked) sendButton.current?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [checked]);

  const pick = async () => {
    setBusy(true);
    setError("");
    setResult(null);
    try {
      const c = await pickPack();
      if (c) setChecked(c);
    } catch (e) {
      setChecked(null);
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  const send = async () => {
    setError("");
    try {
      setResult(await sendPack());
    } catch (e) {
      setError(e.message);
    }
  };

  const info = checked?.info;
  return (
    <>
      <section className="card">
        <h2>Add a pack</h2>
        <p className="muted">
          Resource packs, behaviour packs, add-ons and worlds for Minecraft Bedrock: .mcpack, .mcaddon, .mcworld or .mctemplate files.
        </p>
        <button type="button" className="primary big" onClick={pick} disabled={busy}>
          {busy ? "Checking..." : "Choose a file"}
        </button>
        <p className="muted small">
          You can also open a pack file with Breeze from your browser's downloads or a file manager, or share it to Breeze.
        </p>
        {shownError && <p className="error">{shownError}</p>}
      </section>

      {info && (
        <section className="card">
          <p className="meta">
            {checked.source === "picker" ? "Chosen file" : "Opened with Breeze"} · {KIND[info.kind]} · {megabytes(info.size)}
          </p>
          <h3 className="pack-file">{info.fileName}</h3>
          {info.packs.map((p) => (
            <div className="item" key={`${p.uuid}-${p.name}`}>
              <p className="pack-name">{p.name}</p>
              <p className="meta">{p.kind} · Version {p.version}</p>
            </div>
          ))}
          {info.worldName && (
            <div className="item">
              <p className="pack-name">{info.worldName}</p>
              <p className="meta">World</p>
            </div>
          )}
          {info.nested.length > 0 && (
            <div className="item">
              <p className="meta">Contains {info.nested.join(", ")}</p>
            </div>
          )}
          <p className="muted small">Checked: a Minecraft Bedrock file with a pack manifest or a world. Only add packs from people you trust.</p>
          <button type="button" className="primary" ref={sendButton} onClick={send}>Send to Minecraft</button>
          {result?.handedOver && (
            <div className="ok">
              <p>Handed to Minecraft. The game shows its import now.</p>
              <p className="muted small">Resource packs then appear under Settings, Global Resources, or in a world's settings.</p>
            </div>
          )}
          {result && !result.handedOver && (
            <p className="error">
              {result.reason === "not_installed"
                ? "Minecraft is not installed on this phone. Install Minecraft from Google Play, then try again."
                : "Minecraft did not accept the file. Update Minecraft and try again."}
            </p>
          )}
        </section>
      )}

      <section className="card">
        <h2>Where to find packs</h2>
        <button type="button" className="secondary" onClick={() => openPackSite("https://mcpedl.com/").catch((e) => setError(e.message))}>
          MCPEDL
        </button>
        <p className="muted small">
          Download a pack in your browser, then open it with Breeze. The Minecraft Marketplace is inside the game. Modrinth has
          Minecraft: Java Edition packs only, which do not work in Bedrock.
        </p>
      </section>
    </>
  );
}
