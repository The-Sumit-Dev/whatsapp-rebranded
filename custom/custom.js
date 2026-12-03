// Custom JS for WhatsApp Web
// Runs on every page load inside the Tauri WebView.

(() => {
  if (window.__waRebrandedLoaded) return;
  window.__waRebrandedLoaded = true;

  // Force WhatsApp Web dark mode
  try {
    if (localStorage.getItem("theme") !== '"dark"') {
      localStorage.setItem("theme", '"dark"');
    }
  } catch (_) {}

  const applyDarkClass = () => {
    if (document.body && !document.body.classList.contains("dark")) {
      document.body.classList.add("dark");
    }
  };

  applyDarkClass();

  if (document.body) {
    const observer = new MutationObserver(applyDarkClass);
    observer.observe(document.body, {
      attributes: true,
      attributeFilter: ["class"],
    });
  }

  console.log("[WhatsApp Rebranded] Dark mode & custom JS loaded.");

  // Keyboard shortcut: F5 / Ctrl+R to reload
  window.addEventListener("keydown", (e) => {
    if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r")) {
      e.preventDefault();
      window.location.reload();
    }
  });
})();
