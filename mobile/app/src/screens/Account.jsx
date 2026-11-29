import { shownName } from "../api.js";

export default function Account({ account, onSignIn, onSignOut }) {
  if (!account) {
    return (
      <section className="card">
        <h2>Account</h2>
        <p className="muted">Sign in with the Breeze account you use on your computer.</p>
        <button type="button" className="primary" onClick={onSignIn}>Sign in</button>
      </section>
    );
  }
  return (
    <section className="card">
      <h2>Account</h2>
      <p className="account-name">{shownName(account)}</p>
      {account.edition === "bedrock" && (
        <div className="note">
          <p className="meta">Bedrock account</p>
          <p className="muted small">
            This Breeze account comes from your Xbox profile, because this Microsoft account does not have Minecraft: Java Edition.
            Capes and other Breeze cosmetics are for the Java Edition mod, so they are not available on this account. The add-on,
            packs and news work as usual.
          </p>
        </div>
      )}
      <p className="muted small">Signed in to Breeze on this phone. Minecraft itself still signs in with your Microsoft account.</p>
      <button type="button" className="secondary" onClick={onSignOut}>Sign out</button>
      <p className="muted small version">Breeze for phones {__APP_VERSION__}</p>
    </section>
  );
}
