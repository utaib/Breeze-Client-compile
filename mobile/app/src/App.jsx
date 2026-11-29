import { useCallback, useEffect, useState } from "react";
import { getAccount, incomingPack, shownName, signOut, uiReady } from "./api.js";
import SignIn from "./screens/SignIn.jsx";
import Home from "./screens/Home.jsx";
import Addon from "./screens/Addon.jsx";
import Account from "./screens/Account.jsx";
import Packs from "./screens/Packs.jsx";

const TABS = [
  { id: "home", label: "Home" },
  { id: "addon", label: "Add-on" },
  { id: "packs", label: "Packs" },
  { id: "account", label: "Account" },
];

export default function App() {
  // undefined while loading, null when signed out.
  const [account, setAccount] = useState(undefined);
  const [skipped, setSkipped] = useState(false);
  const [tab, setTab] = useState("home");
  const [accountError, setAccountError] = useState("");
  // The pack that passed its checks (picked or opened with Breeze).
  const [checked, setChecked] = useState(null);
  const [incomingError, setIncomingError] = useState("");

  // A pack opened with Breeze (or shared to it) arrives while the app starts
  // or comes back to the front: show it on the Packs tab.
  useEffect(() => {
    const look = () =>
      incomingPack()
        .then((c) => {
          if (!c) return;
          setIncomingError("");
          setChecked(c);
          setSkipped(true);
          setTab("packs");
        })
        .catch((e) => {
          setChecked(null);
          setIncomingError(e.message);
          setSkipped(true);
          setTab("packs");
        });
    look();
    // Opening a file with Breeze does not always tell the page it is back in
    // front, so it also asks every two seconds while it is visible (a call
    // into the app, no network).
    const onVisible = () => document.visibilityState === "visible" && look();
    document.addEventListener("visibilitychange", onVisible);
    const every = setInterval(onVisible, 2000);
    return () => {
      document.removeEventListener("visibilitychange", onVisible);
      clearInterval(every);
    };
  }, []);

  useEffect(() => {
    getAccount()
      .then((a) => setAccount(a || null))
      .catch((e) => {
        setAccount(null);
        setAccountError(e.message);
      });
  }, []);

  const screen = account === undefined ? "loading" : !account && !skipped ? "sign-in" : tab;
  useEffect(() => {
    if (screen !== "loading") uiReady(screen);
  }, [screen]);

  const onSignOut = useCallback(async () => {
    await signOut().catch(() => {});
    setAccount(null);
    setSkipped(true);
  }, []);

  if (screen === "loading") return <div className="splash"><Logo /></div>;

  if (screen === "sign-in") {
    return (
      <SignIn
        notice={accountError}
        onDone={(a) => { setAccount(a); setTab("home"); }}
        onSkip={() => setSkipped(true)}
      />
    );
  }

  return (
    <div className="app">
      <header className="top">
        <Logo small />
        <span className="who">{account ? shownName(account) : "Not signed in"}</span>
      </header>
      <main className="content">
        {tab === "home" && <Home onGoToAddon={() => setTab("addon")} />}
        {tab === "addon" && <Addon />}
        {tab === "packs" && <Packs checked={checked} setChecked={setChecked} incomingError={incomingError} />}
        {tab === "account" && (
          <Account account={account} onSignIn={() => setSkipped(false)} onSignOut={onSignOut} />
        )}
      </main>
      <nav className="tabs">
        {TABS.map((t) => (
          <button key={t.id} type="button" className={tab === t.id ? "on" : ""} onClick={() => setTab(t.id)}>
            {t.label}
          </button>
        ))}
      </nav>
    </div>
  );
}

export function Logo({ small }) {
  return (
    <div className={`logo ${small ? "small" : ""}`}>
      <img src="/breeze.png" alt="" />
      <span>Breeze</span>
    </div>
  );
}
