const { invoke } = window.__TAURI__.core;
const REQUIRE_LICENSE = false; // Flip to true before compiling buyer builds

const ACTIVITY_HEADERS = {
  playing: "PLAYING A GAME",
  listening: "LISTENING TO",
  watching: "WATCHING",
  competing: "COMPETING IN",
};

let config = null;
let selectedTimerMode = "elapsed";
let previewSeconds = 0;

const $ = (id) => document.getElementById(id);

function showToast(msg, isError = false) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.toggle("err", isError);
  clearTimeout(el._t);
  el._t = setTimeout(() => (el.textContent = ""), 3500);
}

function updateStatusPill(status) {
  const pill = $("status-pill");
  const text = $("status-text");
  pill.classList.remove("connected", "waiting", "paused");

  if (status.paused) {
    pill.classList.add("paused");
    text.textContent = "Paused";
  } else if (status.connected) {
    pill.classList.add("connected");
    text.textContent = "Connected to Discord";
  } else {
    pill.classList.add("waiting");
    text.textContent = "Waiting for Discord";
  }
}

function readFormPresence() {
  const rawSize = parseInt($("party-size").value, 10);
  const rawMax = parseInt($("party-max").value, 10);
  const validParty =
    !Number.isNaN(rawSize) &&
    !Number.isNaN(rawMax) &&
    rawSize > 0 &&
    rawMax >= rawSize;

  return {
    activity_type: $("activity-type").value || "playing",
    party_size: validParty ? rawSize : null,
    party_max: validParty ? rawMax : null,
    details: $("details").value.trim(),
    state: $("state").value.trim(),
    timer_mode: selectedTimerMode,
    countdown_minutes: Math.max(1, parseInt($("countdown-minutes").value, 10) || 30),
    large_image: $("large-image").value.trim(),
    large_text: $("large-text").value.trim(),
    small_image: $("small-image").value.trim(),
    small_text: $("small-text").value.trim(),
    button1: {
      label: $("btn1-label").value.trim(),
      url: $("btn1-url").value.trim(),
    },
    button2: {
      label: $("btn2-label").value.trim(),
      url: $("btn2-url").value.trim(),
    },
  };
}

function fillForm(p) {
  $("activity-type").value = p.activity_type || "playing";
  $("party-size").value = p.party_size ?? "";
  $("party-max").value = p.party_max ?? "";
  $("details").value = p.details || "";
  $("state").value = p.state || "";
  setTimerMode(p.timer_mode || "elapsed");
  $("countdown-minutes").value = p.countdown_minutes || 30;
  $("large-image").value = p.large_image || "";
  $("large-text").value = p.large_text || "";
  $("small-image").value = p.small_image || "";
  $("small-text").value = p.small_text || "";
  $("btn1-label").value = p.button1?.label || "";
  $("btn1-url").value = p.button1?.url || "";
  $("btn2-label").value = p.button2?.label || "";
  $("btn2-url").value = p.button2?.url || "";
  updatePreview();
}

function setTimerMode(mode) {
  selectedTimerMode = mode;
  document.querySelectorAll("#timer-group button").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.mode === mode);
  });
  $("countdown-wrap").classList.toggle("hidden", mode !== "countdown");
  previewSeconds = 0;
  updatePreview();
}

function formatClock(totalSec) {
  const m = String(Math.floor(totalSec / 60)).padStart(2, "0");
  const s = String(totalSec % 60).padStart(2, "0");
  return `${m}:${s}`;
}

function updatePreview() {
  const p = readFormPresence();

  $("prev-header").textContent = ACTIVITY_HEADERS[p.activity_type] || "PLAYING A GAME";

  $("prev-details").textContent = p.details;
  $("prev-details").classList.toggle("hidden", !p.details);

  const partySuffix =
    p.party_size && p.party_max ? ` (${p.party_size} of ${p.party_max})` : "";
  const stateLine = `${p.state}${partySuffix}`.trim();
  $("prev-state").textContent = stateLine;
  $("prev-state").classList.toggle("hidden", !stateLine);

  // Timer line
  const timerEl = $("prev-timer");
  if (p.timer_mode === "elapsed") {
    timerEl.textContent = `${formatClock(previewSeconds)} elapsed`;
    timerEl.classList.remove("hidden");
  } else if (p.timer_mode === "countdown") {
    const left = Math.max(0, p.countdown_minutes * 60 - previewSeconds);
    timerEl.textContent = `${formatClock(left)} left`;
    timerEl.classList.remove("hidden");
  } else {
    timerEl.classList.add("hidden");
  }

  // Large image preview (direct URLs)
  const largeImg = $("prev-large-img");
  const fallback = $("prev-large-fallback");
  if (p.large_image.startsWith("http://") || p.large_image.startsWith("https://")) {
    largeImg.src = p.large_image;
    largeImg.title = p.large_text;
    largeImg.classList.remove("hidden");
    fallback.classList.add("hidden");
  } else {
    largeImg.classList.add("hidden");
    fallback.classList.remove("hidden");
  }

  // Small badge preview
  const smallImg = $("prev-small-img");
  if (p.small_image.startsWith("http://") || p.small_image.startsWith("https://")) {
    smallImg.src = p.small_image;
    smallImg.title = p.small_text;
    smallImg.classList.remove("hidden");
  } else {
    smallImg.classList.add("hidden");
  }

  // Clickable buttons preview
  const btnBox = $("prev-buttons");
  btnBox.innerHTML = "";
  [p.button1, p.button2].forEach((b) => {
    if (b.label && (b.url.startsWith("http://") || b.url.startsWith("https://"))) {
      const div = document.createElement("div");
      div.className = "dc-btn";
      div.textContent = b.label;
      btnBox.appendChild(div);
    }
  });
}

function renderPresets() {
  const select = $("preset-select");
  const ruleSelect = $("rule-preset");
  const currentVal = select.value;

  select.innerHTML = `<option value="">-- Select Preset --</option>`;
  ruleSelect.innerHTML = "";

  config.presets.forEach((pr) => {
    const opt1 = new Option(pr.name, pr.id);
    const opt2 = new Option(pr.name, pr.id);
    select.add(opt1);
    ruleSelect.add(opt2);
  });

  if (config.presets.some((p) => p.id === currentVal)) {
    select.value = currentVal;
  }
}

function renderRules() {
  const list = $("rules-list");
  list.innerHTML = "";

  if (!config.auto_rules.length) {
    list.innerHTML = `<div class="empty-rules">No rules yet. Add a window keyword above.</div>`;
    return;
  }

  config.auto_rules.forEach((rule, idx) => {
    const preset = config.presets.find((p) => p.id === rule.preset_id);
    const row = document.createElement("div");
    row.className = "rule-item";

    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = rule.enabled;
    cb.onchange = async () => {
      config.auto_rules[idx].enabled = cb.checked;
      await invoke("save_app_config", { config });
    };

    const kw = document.createElement("span");
    kw.className = "rule-kw";
    kw.textContent = rule.keyword;

    const arrow = document.createElement("span");
    arrow.className = "rule-arrow";
    arrow.textContent = "→";

    const pr = document.createElement("span");
    pr.className = "rule-preset";
    pr.textContent = preset ? preset.name : "Deleted preset";

    const del = document.createElement("button");
    del.className = "rule-del";
    del.textContent = "×";
    del.onclick = async () => {
      config.auto_rules.splice(idx, 1);
      await invoke("save_app_config", { config });
      renderRules();
    };

    row.append(cb, kw, arrow, pr, del);
    list.appendChild(row);
  });
}

async function initAutostartToggle() {
  const toggle = $("autostart-toggle");
  try {
    toggle.checked = await invoke("plugin:autostart|is_enabled");
    toggle.onchange = async () => {
      try {
        if (toggle.checked) {
          await invoke("plugin:autostart|enable");
          showToast("Autostart enabled");
        } else {
          await invoke("plugin:autostart|disable");
          showToast("Autostart disabled");
        }
      } catch (e) {
        toggle.checked = !toggle.checked;
        showToast("Autostart failed", true);
      }
    };
  } catch (_) {
    toggle.disabled = true;
  }
}

async function boot() {
  config = await invoke("get_config");
  renderPresets();
  renderRules();
  fillForm(config.active_presence);
  await initAutostartToggle();

  const status = await invoke("get_status");
  updateStatusPill(status);

  // License check if enabled for buyer distribution
  if (REQUIRE_LICENSE) {
    const valid = config.license_key
      ? await invoke("check_license_key", { key: config.license_key })
      : false;
    if (!valid) {
      $("modal-license").classList.remove("hidden");
    } else if (!config.app_id) {
      $("modal-appid").classList.remove("hidden");
    }
  } else if (!config.app_id) {
    $("modal-appid").classList.remove("hidden");
  }

  // Graceful fallback if pasted image URL fails to load
  $("prev-large-img").onerror = () => {
    $("prev-large-img").classList.add("hidden");
    $("prev-large-fallback").classList.remove("hidden");
  };
  $("prev-small-img").onerror = () => $("prev-small-img").classList.add("hidden");

  // Live preview bindings
  document.querySelectorAll(".left-panel input").forEach((inp) => {
    inp.addEventListener("input", updatePreview);
  });
  $("activity-type").addEventListener("change", updatePreview);

  document.querySelectorAll("#timer-group button").forEach((btn) => {
    btn.onclick = () => setTimerMode(btn.dataset.mode);
  });

  // Live ticking preview clock
  setInterval(() => {
    previewSeconds++;
    updatePreview();
  }, 1000);

  // Sync Discord connection badge every 5s
  setInterval(async () => {
    const st = await invoke("get_status");
    updateStatusPill(st);
  }, 5000);

  // Preset load / save / delete
  $("preset-select").onchange = () => {
    const found = config.presets.find((p) => p.id === $("preset-select").value);
    if (found) fillForm(found.presence);
  };

  $("btn-save-preset").onclick = async () => {
    const name = prompt("Enter a name for this preset:");
    if (!name || !name.trim()) return;
    const id =
      name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-") +
      "-" +
      Date.now().toString().slice(-3);
    config.presets.push({ id, name: name.trim(), presence: readFormPresence() });
    await invoke("save_app_config", { config });
    renderPresets();
    $("preset-select").value = id;
    showToast(`Saved "${name.trim()}"`);
  };

  $("btn-del-preset").onclick = async () => {
    const id = $("preset-select").value;
    if (!id) return showToast("Select a preset first", true);
    config.presets = config.presets.filter((p) => p.id !== id);
    await invoke("save_app_config", { config });
    renderPresets();
    renderRules();
    showToast("Preset deleted");
  };

  // Apply & Clear RPC
  $("btn-apply").onclick = async () => {
    if (!config.app_id) {
      $("modal-appid").classList.remove("hidden");
      return;
    }
    try {
      const presence = readFormPresence();
      config.active_presence = presence;
      const st = await invoke("apply_presence", { appId: config.app_id, presence });
      updateStatusPill(st);
      previewSeconds = 0;
      showToast("Discord status updated!");
    } catch (err) {
      showToast(String(err), true);
    }
  };

  $("btn-clear").onclick = async () => {
    const st = await invoke("clear_presence");
    updateStatusPill(st);
    showToast("Presence paused & cleared");
  };

  // Add Auto-Switch Rule
  $("btn-add-rule").onclick = async () => {
    const keyword = $("rule-keyword").value.trim();
    const preset_id = $("rule-preset").value;
    if (!keyword || !preset_id) return showToast("Enter keyword & preset", true);
    config.auto_rules.push({ keyword, preset_id, enabled: true });
    $("rule-keyword").value = "";
    await invoke("save_app_config", { config });
    renderRules();
    showToast("Auto-Switch rule added");
  };

  // App ID Modal controls
  $("btn-open-appid").onclick = () => {
    $("input-appid").value = config.app_id || "";
    $("modal-appid").classList.remove("hidden");
  };

  $("btn-cancel-appid").onclick = () => $("modal-appid").classList.add("hidden");

  $("btn-dev-portal").onclick = async () => {
    await invoke("plugin:opener|open_url", {
      url: "https://discord.com/developers/applications",
    });
  };

  $("btn-save-appid").onclick = async () => {
    const id = $("input-appid").value.trim();
    if (!id) return showToast("Paste a valid Application ID", true);
    config.app_id = id;
    await invoke("save_app_config", { config });
    $("modal-appid").classList.add("hidden");
    showToast("App ID saved");
  };

  // Offline License Key Activation
  $("btn-activate").onclick = async () => {
    const key = $("input-license").value.trim().toUpperCase();
    const ok = await invoke("check_license_key", { key });
    if (!ok) {
      $("license-error").classList.remove("hidden");
      return;
    }
    config.license_key = key;
    await invoke("save_app_config", { config });
    $("modal-license").classList.add("hidden");
    if (!config.app_id) $("modal-appid").classList.remove("hidden");
    showToast("License activated!");
  };
}

window.addEventListener("DOMContentLoaded", boot);