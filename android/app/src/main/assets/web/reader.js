(function () {
  let currentMatches = [];
  let activeMatchIdx = -1;

  function applyThemeAndStyle(theme, fontSizePx, lineHeight, marginPx, noWrap) {
    document.body.classList.remove("theme-light", "theme-sepia", "theme-dark");
    document.body.classList.add("theme-" + (theme || "light"));
    document.body.classList.toggle("no-wrap", !!noWrap);
    const root = document.documentElement.style;
    if (fontSizePx) root.setProperty("--font-size", fontSizePx + "px");
    if (lineHeight) root.setProperty("--line-height", String(lineHeight));
    if (marginPx !== undefined && marginPx !== null) {
      root.setProperty("--page-pad", marginPx + "px");
    }
  }

  window.updateTypography = function (theme, fontSizePx, lineHeight, marginPx, noWrap) {
    applyThemeAndStyle(theme, fontSizePx, lineHeight, marginPx, noWrap);
  };

  window.setDocumentContent = async function (html, theme, fontSizePx, lineHeight, marginPx, noWrap) {
    applyThemeAndStyle(theme, fontSizePx, lineHeight, marginPx, noWrap);
    const container = document.getElementById("content");
    container.innerHTML = html || "";
    document.body.classList.toggle("is-html-doc", !!container.querySelector(".html-doc"));
    currentMatches = [];
    activeMatchIdx = -1;

    if (window.renderMathInElement) {
      try {
        window.renderMathInElement(container, {
          delimiters: [
            { left: "$$", right: "$$", display: true },
            { left: "\\[", right: "\\]", display: true },
            { left: "$", right: "$", display: false },
            { left: "\\(", right: "\\)", display: false }
          ],
          throwOnError: false
        });
      } catch (e) {
        console.warn("KaTeX render error", e);
      }
    }

    if (window.mermaid) {
      try {
        const isDark = theme === "dark";
        window.mermaid.initialize({
          startOnLoad: false,
          theme: isDark ? "dark" : "default",
          securityLevel: "strict"
        });
        const nodes = container.querySelectorAll(".mermaid");
        if (nodes.length > 0) {
          await window.mermaid.run({ nodes: nodes });
        }
      } catch (e) {
        console.warn("Mermaid render error", e);
      }
    }

    if (window.ABCJS) {
      try {
        const abcNodes = container.querySelectorAll(".abc-render[data-abc]");
        abcNodes.forEach((node) => {
          const src = node.getAttribute("data-abc") || "";
          window.ABCJS.renderAbc(node, src, {
            responsive: "resize",
            add_classes: true
          });
        });
      } catch (e) {
        console.warn("ABCJS render error", e);
      }
    }
  };

  window.setSvgBgMode = function (mode) {
    const stages = document.querySelectorAll(".svg-stage");
    stages.forEach((st) => {
      st.classList.remove("bg-light", "bg-dark", "bg-checker");
      st.classList.add("bg-" + (mode || "light"));
    });
  };

  window.scrollToAnchor = function (anchor) {
    if (!anchor) return;
    const clean = anchor.split("#").pop();
    const el = document.getElementById(clean) || document.querySelector("[name='" + CSS.escape(clean) + "']");
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  };

  function clearHighlights(root) {
    const marks = root.querySelectorAll("mark.sg-hit");
    marks.forEach((m) => {
      const parent = m.parentNode;
      if (parent) {
        parent.replaceChild(document.createTextNode(m.textContent), m);
        parent.normalize();
      }
    });
    currentMatches = [];
    activeMatchIdx = -1;
  }

  window.highlightQuery = function (query) {
    const container = document.getElementById("content");
    clearHighlights(container);
    const q = (query || "").trim();
    if (!q) return 0;

    const lowerQ = q.toLowerCase();
    const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT, null);
    const textNodes = [];
    let node;
    while ((node = walker.nextNode())) {
      if (node.parentElement && !["SCRIPT", "STYLE"].includes(node.parentElement.tagName)) {
        if (node.nodeValue && node.nodeValue.toLowerCase().includes(lowerQ)) {
          textNodes.push(node);
        }
      }
    }

    for (const tn of textNodes) {
      const text = tn.nodeValue;
      const lower = text.toLowerCase();
      let idx = 0;
      const frag = document.createDocumentFragment();
      while (true) {
        const found = lower.indexOf(lowerQ, idx);
        if (found === -1) {
          if (idx < text.length) frag.appendChild(document.createTextNode(text.slice(idx)));
          break;
        }
        if (found > idx) frag.appendChild(document.createTextNode(text.slice(idx, found)));
        const mark = document.createElement("mark");
        mark.className = "sg-hit";
        mark.textContent = text.slice(found, found + q.length);
        frag.appendChild(mark);
        currentMatches.push(mark);
        idx = found + q.length;
      }
      tn.parentNode.replaceChild(frag, tn);
    }

    if (currentMatches.length > 0) {
      window.scrollToMatch(0);
    }
    return currentMatches.length;
  };

  window.scrollToMatch = function (idx) {
    if (currentMatches.length === 0) return;
    if (activeMatchIdx >= 0 && currentMatches[activeMatchIdx]) {
      currentMatches[activeMatchIdx].classList.remove("active");
    }
    activeMatchIdx = ((idx % currentMatches.length) + currentMatches.length) % currentMatches.length;
    const target = currentMatches[activeMatchIdx];
    target.classList.add("active");
    target.scrollIntoView({ behavior: "smooth", block: "center" });
  };

  window.scrollToFraction = function (frac) {
    const maxY = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    const y = Math.max(0, Math.min(1, Number(frac) || 0)) * maxY;
    window.scrollTo(0, y);
  };

  window.getScrollFraction = function () {
    const maxY = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    return Math.max(0, Math.min(1, window.scrollY / maxY));
  };
})();
