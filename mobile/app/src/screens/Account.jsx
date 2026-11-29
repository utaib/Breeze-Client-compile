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
      <p className="account-name">{account.username}</p>
      <p className="muted small">Signed in to Breeze on this phone. Minecraft itself still signs in with your Microsoft account.</p>
      <button type="button" className="secondary" onClick={onSignOut}>Sign out</button>
      <p className="muted small version">Breeze for phones {__APP_VERSION__}</p>
    </section>
  );
}
