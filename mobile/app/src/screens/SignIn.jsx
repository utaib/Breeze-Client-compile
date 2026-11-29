import { useEffect, useRef, useState } from "react";
import { openSignInPage, signInPoll, signInStart, uiReady } from "../api.js";
import { Logo } from "../App.jsx";

/**
 * Breeze sign-in: the device-code flow the website uses. The app shows a
 * short code, opens Microsoft's page in the browser, and asks Breeze every
 * few seconds whether the player approved. Microsoft's tokens stay with the
 * API; the app keeps only the Breeze session, in its private storage.
 */
export default function SignIn({ onDone, onSkip, notice }) {
  const [code, setCode] = useState(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(notice || "");
  const timer = useRef(null);

  useEffect(() => () => clearTimeout(timer.current), []);
  // Runs after the message is on the page: says so in the log for the
  // emulator test (a WebView does not always show new text to uiautomator).
  useEffect(() => {
    if (error) uiReady(error.startsWith("Could not reach Breeze") ? "sign-in-offline" : "sign-in-error");
  }, [error]);

  const poll = (interval) => {
    timer.current = setTimeout(async () => {
      try {
        const r = await signInPoll();
        if (r.status === "done") return onDone(r.account);
        poll(r.interval || interval);
      } catch (e) {
        setCode(null);
        setError(e.message);
      }
    }, Math.max(3, interval) * 1000);
  };

  const start = async () => {
    setBusy(true);
    setError("");
    try {
      const c = await signInStart();
      setCode(c);
      poll(c.interval);
      openSignInPage().catch(() => {});
    } catch (e) {
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  const cancel = () => {
    clearTimeout(timer.current);
    setCode(null);
  };

  return (
    <div className="signin">
      <Logo />
      <h1>Sign in to Breeze</h1>
      <p className="muted">Use the same Microsoft account as Breeze on your computer. No Java Edition? Your Xbox profile gets a Breeze account.</p>

      {!code && (
        <button type="button" className="primary" onClick={start} disabled={busy}>
          {busy ? "Starting..." : "Sign in with Microsoft"}
        </button>
      )}

      {code && (
        <div className="card code-card">
          <p>On Microsoft's page, enter this code:</p>
          <div className="code">{code.userCode}</div>
          <button type="button" className="primary" onClick={() => openSignInPage().catch((e) => setError(e.message))}>
            Open Microsoft sign-in
          </button>
          <p className="muted small">Waiting for you to approve. Come back here when you are done.</p>
          <button type="button" className="link" onClick={cancel}>Cancel</button>
        </div>
      )}

      {error && <p className="error">{error}</p>}

      <button type="button" className="link skip" onClick={onSkip}>Not now</button>
      <p className="muted small">Installing the add-on and opening Minecraft work without an account.</p>
    </div>
  );
}
