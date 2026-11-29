import { useCallback, useEffect, useState } from "react";
import { getAccount, signOut, uiReady } from "./api.js";
import SignIn from "./screens/SignIn.jsx";
import Home from "./screens/Home.jsx";
import Addon from "./screens/Addon.jsx";
import Account from "./screens/Account.jsx";

const TABS = [
  { id: "home", label: "Home" },
  { id: "addon", label: "Add-on" },
  { id: "account", label: "Account" },
];

export default function App() {
  // undefined while loading, null when signed out.
  const [account, setAccount] = useState(undefined);
  const [skipped, setSkipped] = useState(false);
  const [tab, setTab] = useState("home");
  const [accountError, setAccountError] = useState("");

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
        <span className="who">{account ? account.username : "Not signed in"}</span>
      </header>
      <main className="content">
        {tab === "home" && <Home onGoToAddon={() => setTab("addon")} />}
        {tab === "addon" && <Addon />}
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
