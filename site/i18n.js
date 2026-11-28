(() => {
  "use strict";

  document.documentElement.classList.add("js");

  const LANGUAGES = ["en", "fr", "es", "ko"];
  const STORAGE_KEY = "swab-lang";
  const SITE_URL = "https://evanpluchart.github.io/swab/";

  const savedChoice = {
    read() {
      try {
        return localStorage.getItem(STORAGE_KEY);
      } catch {
        return null;
      }
    },

    write(language) {
      try {
        localStorage.setItem(STORAGE_KEY, language);
      } catch {
        return;
      }
    },
  };

  function setMeta(selector, attribute, value) {
    const element = document.querySelector(selector);
    if (element) {
      element.setAttribute(attribute, value);
    }
  }

  function pageUrl(language) {
    if (language === "en") {
      return SITE_URL;
    }
    return `${SITE_URL}?lang=${language}`;
  }

  function translateElements(strings) {
    for (const element of document.querySelectorAll("[data-i18n]")) {
      const text = strings[element.dataset.i18n];
      if (text) {
        element.textContent = text;
      }
    }

    for (const element of document.querySelectorAll("[data-i18n-html]")) {
      const markup = strings[element.dataset.i18nHtml];
      if (markup) {
        element.innerHTML = markup;
      }
    }

    for (const element of document.querySelectorAll("[data-i18n-aria]")) {
      const label = strings[element.dataset.i18nAria];
      if (label) {
        element.setAttribute("aria-label", label);
      }
    }
  }

  function applyLanguage(language) {
    const strings = SWAB_TRANSLATIONS[language];
    if (!strings) {
      return;
    }

    document.documentElement.lang = language;
    document.title = strings["meta.title"];

    setMeta('meta[name="description"]', "content", strings["meta.desc"]);
    setMeta('meta[property="og:title"]', "content", strings["meta.title"]);
    setMeta('meta[property="og:description"]', "content", strings["meta.desc"]);
    setMeta('meta[property="og:locale"]', "content", strings["meta.locale"]);
    setMeta('meta[property="og:url"]', "content", pageUrl(language));
    setMeta('link[rel="canonical"]', "href", pageUrl(language));

    translateElements(strings);
  }

  function markCurrentLanguage(language) {
    for (const link of document.querySelectorAll("a[data-lang]")) {
      link.setAttribute("aria-current", String(link.dataset.lang === language));
    }

    const code = document.getElementById("menubar-language-code");
    if (code) {
      code.textContent = language.toUpperCase();
    }

    document.dispatchEvent(new Event("swab-language"));
  }

  function switchTo(language) {
    savedChoice.write(language);
    applyLanguage(language);
    markCurrentLanguage(language);
  }

  function offerLanguage(language) {
    const strings = SWAB_TRANSLATIONS[language];
    const banner = document.getElementById("lang-offer");
    if (!strings || !banner) {
      return;
    }

    const accept = document.getElementById("lang-offer-yes");
    const dismiss = document.getElementById("lang-offer-no");

    banner.lang = language;
    document.getElementById("lang-offer-text").textContent = strings["offer.text"];
    document.getElementById("lang-offer-no-label").textContent = strings["offer.no"];
    accept.textContent = strings["offer.yes"];

    accept.addEventListener("click", () => {
      switchTo(language);
      banner.hidden = true;
    });

    dismiss.addEventListener("click", () => {
      savedChoice.write("en");
      banner.hidden = true;
    });

    banner.hidden = false;
  }

  function browserLanguage() {
    const preferred = navigator.languages || [navigator.language || ""];
    const codes = preferred.map((tag) => tag.slice(0, 2).toLowerCase());
    return codes.find((code) => LANGUAGES.includes(code));
  }

  function chosenLanguage() {
    const fromAddress = new URLSearchParams(location.search).get("lang");
    if (LANGUAGES.includes(fromAddress)) {
      savedChoice.write(fromAddress);
      return fromAddress;
    }

    const saved = savedChoice.read();
    if (LANGUAGES.includes(saved)) {
      return saved;
    }
    return null;
  }

  const language = chosenLanguage();

  if (language && language !== "en") {
    applyLanguage(language);
  }
  markCurrentLanguage(language || "en");

  if (!language) {
    const suggested = browserLanguage();
    if (suggested && suggested !== "en") {
      offerLanguage(suggested);
    }
  }

  for (const link of document.querySelectorAll("a[data-lang]")) {
    link.addEventListener("click", () => savedChoice.write(link.dataset.lang));
  }
})();
