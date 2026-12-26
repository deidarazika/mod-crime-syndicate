/* Syndicate Companion Shim (v1.2.0)
 * Bakes in all live-tested fixes + v1.2 features:
 *   - Inline-styled bar-less Syndicate OS loading overlay (z-index: 2147483647)
 *   - Unique <style id="syndicate-companion-shim-styles"> (no collision with http_ws.rs)
 *   - Dispatches `viper:ready` and delivers parsed JS objects via window.onHostMessage(obj),
 *     window.viper.onmessage(obj), and `vipermessage` CustomEvent
 *   - Matches .chev, .back, .hdr-back, .btn-back, [data-act="back"], [aria-label*="back" i],
 *     and literal < / ‹ / ← to call window.handleBackAction(); Home calls window.goHome()
 *   - Real-Clock Offline Empire Mode (persisted in localStorage, 1:1 HH:MM + AWAY indicator)
 *   - Blocks physical world actions offline with clean Syndicate OS toast
 *   - ~900 ms bar-less splash transition on online <-> offline switches
 *   - Safe try/catch guards on SW, Wake Lock, requestFullscreen, and localStorage
 */
(function () {
  "use strict";

  window.__SYNDICATE_COMPANION__ = true;

  var STORAGE_KEY_DEVICE = "syndicate_companion_device_key_v1";
  var STORAGE_KEY_ID = "syndicate_companion_device_id_v1";
  var STORAGE_KEY_CACHE = "syndicate_cached_phone_state_v1";
  var STORAGE_KEY_CACHE_TS = "syndicate_cached_phone_state_ts_v1";
  var BACKOFF_BASE_MS = 500;
  var BACKOFF_MAX_MS = 10000;
  var TRANSITION_MS = 900;
  var OFFLINE_LOCATION_ERROR =
    "Error: couldn't track down your location. Are you in Leonida?";

  var ws = null;
  var reconnectTimer = null;
  var reconnectAttempt = 0;
  var wakeLock = null;
  var currentState = {};
  var gameAlive = false;
  var lastAliveKnown = null;
  var hasSyncedOnce = false;
  var msgSeq = 1;
  var pendingCmds = new Map();
  var overlayEl = null;
  var toastEl = null;
  var toastTimer = null;
  var awayBadgeEl = null;
  var transitionTimer = null;
  var offlineClockTimer = null;
  var cachedAnchorMs = 0;

  var OVERLAY_CSS_TEXT = [
    "position:fixed",
    "inset:0",
    "width:100vw",
    "height:100dvh",
    "z-index:2147483647",
    "display:flex",
    "flex-direction:column",
    "align-items:center",
    "justify-content:center",
    "gap:14px",
    "background:radial-gradient(circle at 50% 42%, #152233 0%, #0b0e14 68%)",
    "color:#e8edf7",
    "font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif",
    "transition:opacity 280ms ease",
    "opacity:1",
    "visibility:visible",
    "pointer-events:auto",
    "margin:0",
    "padding:24px",
    "box-sizing:border-box",
  ].join(";");

  // --- 1. Fullscreen Meta, High-DPI CSS & Inline-Styled Overlay ---

  function ensureFullscreenMetaAndStyles() {
    var head = document.head || document.documentElement;

    var existingViewport = document.querySelector('meta[name="viewport"]');
    var viewportContent =
      "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover";
    if (existingViewport) {
      existingViewport.setAttribute("content", viewportContent);
    } else {
      var vp = document.createElement("meta");
      vp.name = "viewport";
      vp.content = viewportContent;
      head.appendChild(vp);
    }

    if (!document.querySelector('meta[name="mobile-web-app-capable"]')) {
      var mwa = document.createElement("meta");
      mwa.name = "mobile-web-app-capable";
      mwa.content = "yes";
      head.appendChild(mwa);
    }

    if (!document.querySelector('meta[name="apple-mobile-web-app-capable"]')) {
      var amwa = document.createElement("meta");
      amwa.name = "apple-mobile-web-app-capable";
      amwa.content = "yes";
      head.appendChild(amwa);
    }

    if (!document.querySelector('link[rel="manifest"]')) {
      var manifest = document.createElement("link");
      manifest.rel = "manifest";
      manifest.href = "/manifest.webmanifest";
      head.appendChild(manifest);
    }

    if (!document.getElementById("syndicate-companion-shim-styles")) {
      var style = document.createElement("style");
      style.id = "syndicate-companion-shim-styles";
      style.textContent = [
        "html, body {",
        "  margin: 0 !important; padding: 0 !important;",
        "  width: 100vw !important; height: 100dvh !important; min-height: 100dvh !important;",
        "  overflow: hidden !important; background: #0b0e14 !important;",
        "  overscroll-behavior: none !important; -webkit-tap-highlight-color: transparent;",
        "  -webkit-font-smoothing: antialiased; text-rendering: optimizeLegibility;",
        "}",
        "img, svg, canvas { image-rendering: high-quality; }",
        ".phone-frame, .phone-bezel, .phone-shell, .device-frame, .phone-wrap, #phone-frame, #phone-shell {",
        "  width: 100vw !important; height: 100dvh !important;",
        "  max-width: none !important; max-height: none !important;",
        "  border: none !important; border-radius: 0 !important; box-shadow: none !important;",
        "  margin: 0 !important; transform: none !important; box-sizing: border-box !important;",
        "  padding-top: env(safe-area-inset-top) !important;",
        "  padding-right: env(safe-area-inset-right) !important;",
        "  padding-bottom: env(safe-area-inset-bottom) !important;",
        "  padding-left: env(safe-area-inset-left) !important;",
        "}",
        ".phone-notch, .dynamic-island, .bezel-notch, .preview-banner, .desktop-hint {",
        "  display: none !important;",
        "}",
        "[data-companion-hide], #syndicate-companion-pairing-row, .companion-pairing-row {",
        "  display: none !important;",
        "}",
      ].join("\n");
      head.appendChild(style);
    }
  }

  function ensureLoadingOverlay() {
    if (overlayEl) return overlayEl;
    var existing = document.getElementById("syndicate-loading-overlay");
    if (existing) {
      existing.style.cssText = OVERLAY_CSS_TEXT;
      overlayEl = existing;
      return existing;
    }

    var mountTarget = document.body || document.documentElement;
    if (!mountTarget) return null;

    var el = document.createElement("div");
    el.id = "syndicate-loading-overlay";
    el.setAttribute("role", "status");
    el.setAttribute("aria-live", "polite");
    el.setAttribute("data-companion-overlay", "true");
    el.style.cssText = OVERLAY_CSS_TEXT;

    el.innerHTML = [
      '<svg id="syndicate-loading-emblem" viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true" ',
      'style="width:64px;height:64px;display:block;flex-shrink:0;opacity:0.9;">',
      '  <rect x="4" y="4" width="56" height="56" rx="14" fill="#141821" stroke="#2b3344" stroke-width="2"/>',
      '  <path d="M18 43 L32 18 L46 43 Z" stroke="#38bdf8" stroke-width="3.2" stroke-linejoin="round"/>',
      '  <circle cx="32" cy="36" r="3.4" fill="#e8edf7"/>',
      "</svg>",
      '<p id="syndicate-loading-wordmark" ',
      'style="font-size:20px;font-weight:700;letter-spacing:0.28em;text-transform:uppercase;color:#e8edf7;margin:4px 0 0;padding-left:0.28em;line-height:1.2;">Syndicate OS</p>',
      '<p id="syndicate-loading-status" ',
      'style="font-size:13px;font-weight:500;letter-spacing:0.04em;color:#9aa6bc;margin:0;text-align:center;line-height:1.4;">Syncing with GTA VI...</p>',
    ].join("");

    mountTarget.appendChild(el);

    try {
      var emblem = document.getElementById("syndicate-loading-emblem");
      if (emblem && typeof emblem.animate === "function") {
        emblem.animate(
          [
            { opacity: 0.48, filter: "drop-shadow(0 0 12px rgba(56,189,248,0.16))" },
            { opacity: 1.0, filter: "drop-shadow(0 0 26px rgba(56,189,248,0.44))" },
            { opacity: 0.48, filter: "drop-shadow(0 0 12px rgba(56,189,248,0.16))" },
          ],
          { duration: 2600, iterations: Infinity, easing: "ease-in-out" }
        );
      }
    } catch (_err) {}

    overlayEl = el;
    return el;
  }

  function setLoadingScreen(visible, statusText) {
    var el = ensureLoadingOverlay();
    if (!el) return;
    var statusEl = document.getElementById("syndicate-loading-status");
    if (statusEl && statusText) statusEl.textContent = statusText;

    if (visible) {
      el.style.display = "flex";
      el.style.opacity = "1";
      el.style.visibility = "visible";
      el.style.pointerEvents = "auto";
    } else {
      el.style.opacity = "0";
      el.style.pointerEvents = "none";
      el.style.visibility = "hidden";
    }
  }

  function flashTransitionOverlay(text) {
    if (transitionTimer) clearTimeout(transitionTimer);
    setLoadingScreen(true, text);
    transitionTimer = setTimeout(function () {
      transitionTimer = null;
      if (hasSyncedOnce) {
        setLoadingScreen(false);
      }
    }, TRANSITION_MS);
  }

  // --- 2. Clean Syndicate OS Toast (for offline world-action errors & queue notes) ---

  function showToast(message, isError) {
    var mountTarget = document.body || document.documentElement;
    if (!mountTarget) return;

    if (!toastEl) {
      toastEl = document.createElement("div");
      toastEl.id = "syndicate-companion-toast";
      toastEl.setAttribute("role", "alert");
      toastEl.style.cssText = [
        "position:fixed",
        "left:50%",
        "bottom:max(28px, calc(env(safe-area-inset-bottom) + 18px))",
        "transform:translateX(-50%)",
        "max-width:min(92vw, 420px)",
        "padding:12px 18px",
        "border-radius:12px",
        "background:rgba(16,20,29,0.96)",
        "border:1px solid #ef4444",
        "color:#e8edf7",
        "font:600 13px/1.4 -apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif",
        "text-align:center",
        "box-shadow:0 12px 32px rgba(0,0,0,0.55)",
        "z-index:2147483646",
        "transition:opacity 200ms ease",
        "opacity:0",
        "pointer-events:none",
      ].join(";");
      mountTarget.appendChild(toastEl);
    }

    toastEl.textContent = message;
    toastEl.style.borderColor = isError ? "#ef4444" : "#38bdf8";
    toastEl.style.opacity = "1";

    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(function () {
      if (toastEl) toastEl.style.opacity = "0";
    }, 3200);
  }

  // --- 3. Real-Clock Offline Empire Mode ("AWAY" pill + 1:1 HH:MM) ---

  function formatRealClockHHMM(date) {
    var h = String(date.getHours()).padStart(2, "0");
    var m = String(date.getMinutes()).padStart(2, "0");
    return h + ":" + m;
  }

  function ensureAwayBadge() {
    if (awayBadgeEl) return awayBadgeEl;
    var mountTarget = document.body || document.documentElement;
    if (!mountTarget) return null;

    var el = document.createElement("div");
    el.id = "syndicate-away-badge";
    el.style.cssText = [
      "position:fixed",
      "top:max(8px, env(safe-area-inset-top))",
      "right:max(10px, env(safe-area-inset-right))",
      "z-index:2147483640",
      "display:none",
      "align-items:center",
      "gap:6px",
      "padding:4px 10px",
      "border-radius:999px",
      "background:rgba(20,24,33,0.88)",
      "border:1px solid #2b3344",
      "color:#9aa6bc",
      "font:600 10px/1 -apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif",
      "letter-spacing:0.08em",
      "text-transform:uppercase",
      "pointer-events:none",
    ].join(";");
    el.innerHTML =
      '<span style="width:6px;height:6px;border-radius:50%;background:#f59e0b;display:inline-block;"></span>' +
      '<span id="syndicate-away-text">AWAY · --:--</span>';

    mountTarget.appendChild(el);
    awayBadgeEl = el;
    return el;
  }

  function updateAwayBadge() {
    var el = ensureAwayBadge();
    if (!el) return;

    if (!hasSyncedOnce || gameAlive) {
      el.style.display = "none";
      return;
    }

    var textEl = document.getElementById("syndicate-away-text");
    if (textEl) {
      textEl.textContent = "AWAY · " + formatRealClockHHMM(new Date());
    }
    el.style.display = "flex";
  }

  function loadCachedPhoneState() {
    try {
      var raw = localStorage.getItem(STORAGE_KEY_CACHE);
      if (!raw) return null;
      var parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object") return null;
      cachedAnchorMs = Number(localStorage.getItem(STORAGE_KEY_CACHE_TS) || Date.now());
      return parsed;
    } catch (_err) {
      return null;
    }
  }

  function saveCachedPhoneState(phoneObj) {
    try {
      if (!phoneObj || typeof phoneObj !== "object") return;
      cachedAnchorMs = Date.now();
      localStorage.setItem(STORAGE_KEY_CACHE, JSON.stringify(phoneObj));
      localStorage.setItem(STORAGE_KEY_CACHE_TS, String(cachedAnchorMs));
    } catch (_err) {}
  }

  function applyRealClockToOfflineState(basePhoneObj) {
    if (!basePhoneObj || typeof basePhoneObj !== "object") return basePhoneObj;
    var cloned;
    try {
      cloned = JSON.parse(JSON.stringify(basePhoneObj));
    } catch (_err) {
      return basePhoneObj;
    }

    var now = new Date();
    var hhmm = formatRealClockHHMM(now);
    cloned.clock = hhmm;
    cloned.time_str = hhmm;
    cloned.offline_away = true;
    cloned.lead_bonus_active = false;

    // Advance numeric remaining timer fields at 1:1 real-world elapsed time.
    var elapsedSec = Math.max(0, Math.floor((Date.now() - (cachedAnchorMs || Date.now())) / 1000));
    var timerKeys = ["rem_s", "remaining_s", "eta_s", "cooldown_s"];
    for (var i = 0; i < timerKeys.length; i++) {
      var k = timerKeys[i];
      if (typeof cloned[k] === "number") {
        cloned[k] = Math.max(0, cloned[k] - elapsedSec);
      }
    }

    return cloned;
  }

  function startOfflineClockLoop() {
    if (offlineClockTimer) return;
    offlineClockTimer = setInterval(function () {
      updateAwayBadge();
      if (hasSyncedOnce && !gameAlive) {
        var base = unwrapPhoneStatePayload(currentState) || loadCachedPhoneState();
        if (base) {
          deliverHostMessage(applyRealClockToOfflineState(base));
        }
      }
    }, 15000);
  }

  function isWorldOnlyAction(action) {
    var a = String(action || "").toLowerCase();
    if (a.indexOf("launch_diversion") === 0) return true;
    return (
      a === "garage_call" ||
      a === "call_vehicle" ||
      a === "call_backup" ||
      a === "soldier_call" ||
      a === "dismiss_backup" ||
      a === "stand_down_crew" ||
      a === "pin_here" ||
      a === "pin_at" ||
      a === "waypoint_at" ||
      a === "set_waypoint" ||
      a === "prop_wp" ||
      a === "pull_over" ||
      a === "trigger_diversion"
    );
  }

  // --- 4. Optional Fullscreen Request (guarded for HTTP LAN) ---

  function isStandaloneDisplay() {
    try {
      if (window.matchMedia) {
        if (window.matchMedia("(display-mode: fullscreen)").matches) return true;
        if (window.matchMedia("(display-mode: standalone)").matches) return true;
      }
      return window.navigator.standalone === true;
    } catch (_err) {
      return false;
    }
  }

  function bindFirstGestureFullscreen() {
    try {
      if (isStandaloneDisplay()) return;
      if (!document.documentElement || typeof document.documentElement.requestFullscreen !== "function") {
        return;
      }

      var tryEnterFullscreen = function () {
        try {
          if (document.fullscreenElement || isStandaloneDisplay()) return;
          var res = document.documentElement.requestFullscreen({ navigationUI: "hide" });
          if (res && typeof res.catch === "function") res.catch(function () {});
        } catch (_err) {}
        document.removeEventListener("pointerup", tryEnterFullscreen, true);
        document.removeEventListener("touchend", tryEnterFullscreen, true);
      };

      document.addEventListener("pointerup", tryEnterFullscreen, true);
      document.addEventListener("touchend", tryEnterFullscreen, true);
    } catch (_err) {}
  }

  // --- 5. Back / Return / Home Navigation Router (.chev + handleBackAction + goHome) ---

  function handleNavHome() {
    if (typeof window.goHome === "function") {
      try {
        window.goHome();
        return true;
      } catch (_err) {}
    }
    window.dispatchEvent(new CustomEvent("syndicate:nav", { detail: { action: "home" } }));
    return false;
  }

  function handleNavBack() {
    if (typeof window.handleBackAction === "function") {
      try {
        window.handleBackAction();
        return true;
      } catch (_err) {}
    }
    return handleNavHome();
  }

  function classifyNavElement(el) {
    if (!el || el.nodeType !== 1) return null;

    var rawText = (el.textContent || "").trim();
    if (rawText === "<" || rawText === "‹" || rawText === "←" || rawText === "❮") {
      return { kind: "back", el: el };
    }

    var hit = el.closest(
      ".chev, .back, .hdr-back, .back-btn, .btn-back, .nav-back, .chin-back, [data-act='back'], [data-action='back'], [data-action='return'], [aria-label*='back' i], [aria-label*='return' i], .home-btn, .btn-home, .nav-home, .chin-home, [data-act='home'], [data-action='home'], [aria-label*='home' i]"
    );
    if (!hit) return null;

    var dataAct = (
      hit.getAttribute("data-act") ||
      hit.getAttribute("data-action") ||
      hit.getAttribute("data-nav") ||
      ""
    ).toLowerCase();
    var aria = (hit.getAttribute("aria-label") || hit.getAttribute("title") || "").toLowerCase();
    var cls = typeof hit.className === "string" ? hit.className.toLowerCase() : "";

    if (
      dataAct === "home" ||
      cls.indexOf("home-btn") !== -1 ||
      cls.indexOf("btn-home") !== -1 ||
      cls.indexOf("nav-home") !== -1 ||
      cls.indexOf("chin-home") !== -1 ||
      aria === "home" ||
      aria.indexOf("go home") !== -1
    ) {
      return { kind: "home", el: hit };
    }

    return { kind: "back", el: hit };
  }

  function installNavigationListeners() {
    try {
      if (window.history && window.history.replaceState) {
        window.history.replaceState({ syndicate: true }, "", window.location.href);
      }
    } catch (_err) {}

    document.addEventListener(
      "click",
      function (ev) {
        var match = classifyNavElement(ev.target);
        if (!match) return;
        ev.preventDefault();
        ev.stopPropagation();
        if (match.kind === "home") {
          handleNavHome();
        } else {
          handleNavBack();
        }
      },
      true
    );

    window.addEventListener("popstate", function () {
      handleNavBack();
    });

    document.addEventListener("keydown", function (ev) {
      var tag = ev.target && ev.target.tagName ? ev.target.tagName.toUpperCase() : "";
      if (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        (ev.target && ev.target.isContentEditable)
      ) {
        return;
      }
      if (ev.key === "Escape" || ev.key === "Backspace") {
        ev.preventDefault();
        handleNavBack();
      }
    });
  }

  // --- 6. JSON Merge Patch & Parsed Host Message Delivery ---

  function applyMergePatch(target, patch) {
    if (patch === null || typeof patch !== "object" || Array.isArray(patch)) {
      return patch;
    }
    var out =
      target && typeof target === "object" && !Array.isArray(target)
        ? Object.assign({}, target)
        : {};
    var keys = Object.keys(patch);
    for (var i = 0; i < keys.length; i++) {
      var k = keys[i];
      if (patch[k] === null) {
        delete out[k];
      } else {
        out[k] = applyMergePatch(out[k], patch[k]);
      }
    }
    return out;
  }

  function unwrapPhoneStatePayload(stateObj) {
    if (!stateObj || typeof stateObj !== "object") return null;
    if (stateObj.phone_state && typeof stateObj.phone_state === "object") {
      return stateObj.phone_state;
    }
    if (Object.keys(stateObj).length > 0 && !stateObj.schema) {
      return stateObj;
    }
    return null;
  }

  function deliverHostMessage(phoneObj) {
    if (!phoneObj || typeof phoneObj !== "object") return;

    // phone_ui.html:5643 expects a PARSED JS object via window.onHostMessage(obj)
    if (typeof window.onHostMessage === "function") {
      try {
        window.onHostMessage(phoneObj);
      } catch (err) {
        console.warn("[SyndicateCompanion] onHostMessage error:", err);
      }
    }

    if (window.viper && typeof window.viper.onmessage === "function") {
      try {
        window.viper.onmessage(phoneObj);
      } catch (err) {
        console.warn("[SyndicateCompanion] viper.onmessage error:", err);
      }
    }

    try {
      window.dispatchEvent(new CustomEvent("vipermessage", { detail: phoneObj }));
    } catch (_err) {}
  }

  function forwardRawActionToBridge(raw) {
    var obj;
    if (typeof raw === "string") {
      try {
        obj = JSON.parse(raw);
      } catch (_err) {
        return;
      }
    } else if (raw && typeof raw === "object") {
      obj = raw;
    } else {
      return;
    }

    if (!obj || typeof obj.action !== "string") return;

    // Immediate local block for physical world actions when GTA VI is closed.
    if (!gameAlive && isWorldOnlyAction(obj.action)) {
      showToast(OFFLINE_LOCATION_ERROR, true);
      return;
    }

    sendCommand(obj.action, obj).catch(function (err) {
      if (err && err.message) {
        showToast(err.message, true);
      }
    });
  }

  function installViperShim() {
    if (!window.viper) window.viper = {};
    window.viper.postMessage = forwardRawActionToBridge;
    window.viper.send = forwardRawActionToBridge;

    // Notify phone_ui.html's attachBridge() that the host bridge is ready.
    try {
      window.dispatchEvent(new Event("viper:ready"));
    } catch (_err) {}
  }

  // --- 7. Wake Lock (guarded) ---

  async function requestWakeLock() {
    try {
      if (!("wakeLock" in navigator) || !navigator.wakeLock) return;
      if (document.visibilityState !== "visible") return;
      wakeLock = await navigator.wakeLock.request("screen");
      if (wakeLock && typeof wakeLock.addEventListener === "function") {
        wakeLock.addEventListener("release", function () {
          wakeLock = null;
        });
      }
    } catch (_err) {}
  }

  document.addEventListener("visibilitychange", function () {
    try {
      if (document.visibilityState === "visible" && !wakeLock) {
        requestWakeLock();
      }
    } catch (_err) {}
  });

  // --- 8. Pairing & WebSocket ---

  function extractHashToken() {
    try {
      var hash = window.location.hash || "";
      if (!hash || hash.indexOf("token=") === -1) return null;
      return new URLSearchParams(hash.slice(1)).get("token");
    } catch (_err) {
      return null;
    }
  }

  function clearHashToken() {
    try {
      if (window.history && window.history.replaceState) {
        window.history.replaceState(
          window.history.state || { syndicate: true },
          "",
          window.location.pathname + window.location.search
        );
      }
    } catch (_err) {}
  }

  async function exchangeTokenIfPresent() {
    var token = extractHashToken();
    if (!token) {
      try {
        return localStorage.getItem(STORAGE_KEY_DEVICE);
      } catch (_err) {
        return null;
      }
    }

    setLoadingScreen(true, "Pairing with PC bridge...");
    try {
      var res = await fetch("/api/pair", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          token: token,
          label: navigator.userAgent ? navigator.userAgent.slice(0, 48) : "Companion Phone",
        }),
      });
      var data = await res.json();
      if (!res.ok || !data.ok || !data.device_key) {
        throw new Error(data.message || "Pairing token invalid or expired");
      }
      localStorage.setItem(STORAGE_KEY_DEVICE, data.device_key);
      localStorage.setItem(STORAGE_KEY_ID, data.device_id || "");
      clearHashToken();
      return data.device_key;
    } catch (err) {
      clearHashToken();
      setLoadingScreen(true, "Pairing failed — rescan QR code");
      try {
        return localStorage.getItem(STORAGE_KEY_DEVICE);
      } catch (_e) {
        return null;
      }
    }
  }

  function handleAliveTransition(nextAlive) {
    if (lastAliveKnown === null) {
      lastAliveKnown = nextAlive;
      if (nextAlive) {
        if (hasSyncedOnce) setLoadingScreen(false);
      } else if (hasSyncedOnce) {
        // Already have cached empire: drop straight in with AWAY indicator.
        setLoadingScreen(false);
      } else {
        setLoadingScreen(true, "Syncing with GTA VI...");
      }
      updateAwayBadge();
      return;
    }

    if (lastAliveKnown !== nextAlive) {
      lastAliveKnown = nextAlive;
      if (nextAlive) {
        flashTransitionOverlay("Syncing with GTA VI...");
      } else if (hasSyncedOnce) {
        flashTransitionOverlay("Switching to offline mode...");
      } else {
        setLoadingScreen(true, "Syncing with GTA VI...");
      }
    }
    updateAwayBadge();
  }

  function emitState(patch) {
    var phoneObj = unwrapPhoneStatePayload(currentState);
    if (phoneObj && Object.keys(phoneObj).length > 0) {
      hasSyncedOnce = true;
      if (gameAlive) {
        saveCachedPhoneState(phoneObj);
      }
    }

    handleAliveTransition(gameAlive);

    var outboundPhone = phoneObj
      ? gameAlive
        ? phoneObj
        : applyRealClockToOfflineState(phoneObj)
      : null;

    if (outboundPhone) {
      deliverHostMessage(outboundPhone);
    }

    var detail = {
      state: currentState,
      phone_state: outboundPhone,
      patch: patch || null,
      game_alive: gameAlive,
      has_synced: hasSyncedOnce,
    };

    window.dispatchEvent(new CustomEvent("syndicate:state", { detail: detail }));
    if (typeof window.onSyndicateState === "function") {
      try {
        window.onSyndicateState(currentState, detail);
      } catch (_err) {}
    }
  }

  function scheduleReconnect() {
    if (reconnectTimer) return;
    var exp = Math.min(BACKOFF_MAX_MS, BACKOFF_BASE_MS * Math.pow(2, reconnectAttempt));
    var jitter = Math.floor(Math.random() * 250);
    reconnectAttempt = Math.min(reconnectAttempt + 1, 8);
    reconnectTimer = setTimeout(function () {
      reconnectTimer = null;
      connectWebSocket();
    }, exp + jitter);
  }

  async function connectWebSocket() {
    var deviceKey = await exchangeTokenIfPresent();
    if (!deviceKey) {
      setLoadingScreen(true, "Unpaired — scan QR in Syndicate OS");
      return;
    }

    var proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    var url =
      proto +
      "//" +
      window.location.host +
      "/ws?device_key=" +
      encodeURIComponent(deviceKey);

    try {
      ws = new WebSocket(url);
    } catch (_err) {
      handleAliveTransition(false);
      scheduleReconnect();
      return;
    }

    ws.onopen = function () {
      reconnectAttempt = 0;
      requestWakeLock();
    };

    ws.onmessage = function (ev) {
      var msg;
      try {
        msg = JSON.parse(ev.data);
      } catch (_err) {
        return;
      }

      if (msg.type === "auth_error") {
        try {
          localStorage.removeItem(STORAGE_KEY_DEVICE);
          localStorage.removeItem(STORAGE_KEY_ID);
        } catch (_e) {}
        gameAlive = false;
        setLoadingScreen(true, "Device key expired — rescan QR");
        ws.close();
        return;
      }

      if (msg.type === "auth_ok") {
        gameAlive = Boolean(msg.game_alive);
        if (!hasSyncedOnce && !gameAlive) {
          setLoadingScreen(true, "Syncing with GTA VI...");
        }
        return;
      }

      if (msg.type === "state_full") {
        gameAlive = Boolean(msg.game_alive) && (msg.state ? msg.state.game_online !== false : true);
        if (msg.state && Object.keys(msg.state).length > 0) {
          currentState = msg.state;
        }
        emitState(msg.state || null);
        return;
      }

      if (msg.type === "state_diff") {
        currentState = applyMergePatch(currentState, msg.patch || {});
        gameAlive = Boolean(msg.game_alive) && currentState.game_online !== false;
        emitState(msg.patch);
        return;
      }

      if (msg.type === "game_status") {
        gameAlive = Boolean(msg.game_alive);
        emitState(null);
        return;
      }

      if (msg.type === "cmd_queued" && msg.client_id && pendingCmds.has(msg.client_id)) {
        var entry = pendingCmds.get(msg.client_id);
        pendingCmds.delete(msg.client_id);
        entry.resolve({ ok: true, seq: msg.seq });
        return;
      }

      if (msg.type === "cmd_offline_queued" && msg.client_id && pendingCmds.has(msg.client_id)) {
        var qEntry = pendingCmds.get(msg.client_id);
        pendingCmds.delete(msg.client_id);
        showToast("Queued for next GTA VI session (" + msg.queue_len + ")", false);
        qEntry.resolve({ ok: true, queued: true, queue_len: msg.queue_len });
        return;
      }

      if (msg.type === "cmd_error" && msg.client_id && pendingCmds.has(msg.client_id)) {
        var errEntry = pendingCmds.get(msg.client_id);
        pendingCmds.delete(msg.client_id);
        var errMsg = msg.message || msg.code || "command failed";
        if (msg.code === "offline_world_action") {
          showToast(OFFLINE_LOCATION_ERROR, true);
        }
        errEntry.reject(new Error(errMsg));
      }
    };

    ws.onclose = function () {
      ws = null;
      gameAlive = false;
      pendingCmds.forEach(function (entry) {
        entry.reject(new Error("connection lost"));
      });
      pendingCmds.clear();
      handleAliveTransition(false);
      scheduleReconnect();
    };

    ws.onerror = function () {
      if (ws) {
        try {
          ws.close();
        } catch (_err) {}
      }
    };
  }

  function sendCommand(action, payload) {
    return new Promise(function (resolve, reject) {
      if (!gameAlive && isWorldOnlyAction(action)) {
        showToast(OFFLINE_LOCATION_ERROR, true);
        reject(new Error(OFFLINE_LOCATION_ERROR));
        return;
      }
      if (!ws || ws.readyState !== WebSocket.OPEN) {
        reject(new Error("companion not connected"));
        return;
      }
      var clientId = "c_" + msgSeq++;
      pendingCmds.set(clientId, { resolve: resolve, reject: reject });
      ws.send(
        JSON.stringify({
          type: "cmd",
          client_id: clientId,
          issued_unix_ms: Date.now(),
          action: action,
          payload: payload || {},
        })
      );
      setTimeout(function () {
        if (pendingCmds.has(clientId)) {
          pendingCmds.delete(clientId);
          reject(new Error("command ack timeout"));
        }
      }, 4000);
    });
  }

  function registerServiceWorker() {
    try {
      if (
        "serviceWorker" in navigator &&
        navigator.serviceWorker &&
        typeof navigator.serviceWorker.register === "function"
      ) {
        navigator.serviceWorker.register("/sw.js").catch(function () {});
      }
    } catch (_err) {}
  }

  // --- Public API ---

  window.SyndicateCompanion = {
    isCompanion: true,
    version: "1.2.0",
    send: sendCommand,
    getState: function () {
      return currentState;
    },
    getPhoneState: function () {
      return unwrapPhoneStatePayload(currentState);
    },
    isGameAlive: function () {
      return gameAlive;
    },
    hasSynced: function () {
      return hasSyncedOnce;
    },
    unpair: function () {
      try {
        localStorage.removeItem(STORAGE_KEY_DEVICE);
        localStorage.removeItem(STORAGE_KEY_ID);
      } catch (_e) {}
      gameAlive = false;
      if (ws) ws.close();
      setLoadingScreen(true, "Unpaired — scan QR in Syndicate OS");
    },
    requestWakeLock: requestWakeLock,
    nav: {
      back: handleNavBack,
      home: handleNavHome,
    },
  };

  // --- Boot Sequence ---
  ensureFullscreenMetaAndStyles();
  ensureLoadingOverlay();

  var cached = loadCachedPhoneState();
  if (cached) {
    hasSyncedOnce = true;
    currentState = { schema: 1, game_online: false, phone_state: cached };
    setLoadingScreen(false);
    updateAwayBadge();
  } else {
    setLoadingScreen(true, "Syncing with GTA VI...");
  }

  installViperShim();

  function startAsyncFeatures() {
    ensureAwayBadge();
    if (cached) {
      deliverHostMessage(applyRealClockToOfflineState(cached));
    }
    installNavigationListeners();
    bindFirstGestureFullscreen();
    registerServiceWorker();
    startOfflineClockLoop();
    connectWebSocket();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", startAsyncFeatures);
  } else {
    startAsyncFeatures();
  }
})();
