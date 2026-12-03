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

  // Hide WhatsApp Desktop download promos (right intro card, left sidebar bottom banner, login promo)
  const hideDownloadPromos = () => {
    // 1. Right-side intro panel "Download WhatsApp for Windows" card
    const introCard = document.querySelector('[data-testid="intro_panel_v2_title_card"]');
    if (introCard && introCard.style.display !== "none") {
      introCard.style.setProperty("display", "none", "important");
    }

    // 2. Left sidebar bottom "Get WhatsApp for Windows" banner (outside #pane-side)
    const side = document.getElementById("side");
    if (side) {
      for (const child of side.children) {
        if (child.id === "pane-side") continue;
        const text = child.innerText || "";
        if (/get whatsapp for (windows|mac)/i.test(text) || /download whatsapp/i.test(text)) {
          if (child.style.display !== "none") {
            child.style.setProperty("display", "none", "important");
          }
        }
      }
    }

    // 3. Fallback for any download promo banner inside #side (outside #pane-side)
    const promoTexts = ["Get WhatsApp for Windows", "Download WhatsApp for Windows"];
    for (const needle of promoTexts) {
      const spans = document.querySelectorAll("span, h2, a, button");
      for (const el of spans) {
        if (el.closest("#main") || el.closest("#pane-side")) continue;
        if ((el.textContent || "").trim() === needle) {
          const container =
            el.closest('[data-testid="intro_panel_v2_title_card"]') ||
            el.closest("#side > div");
          if (container) {
            container.style.setProperty("display", "none", "important");
          }
        }
      }
    }
  };

  hideDownloadPromos();
  if (document.body) {
    const promoObserver = new MutationObserver(hideDownloadPromos);
    promoObserver.observe(document.body, { childList: true, subtree: true });
  }

  // Keyboard shortcut: F5 / Ctrl+R to reload
  window.addEventListener("keydown", (e) => {
    if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r")) {
      e.preventDefault();
      window.location.reload();
    }
  });
})();
