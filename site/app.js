// The tab bar that follows the tour, the demo player, the legal pages' language switch, copy buttons.
(() => {
  const top = document.querySelector(".top");
  const onScroll = () => top.classList.toggle("scrolled", scrollY > 8);
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  const tabs = [...document.querySelectorAll(".tabs a")];
  const shots = [...document.querySelectorAll(".screens img[data-for]")];
  const ink = document.querySelector(".ink");
  // One underline slides to the current tab, as in the app.
  const slide = () => {
    const tab = tabs.find((t) => t.getAttribute("aria-current") === "true");
    if (ink && tab) ink.style.translate = `${tab.offsetLeft + (tab.offsetWidth - ink.offsetWidth) / 2}px 0`;
  };
  const show = (id) => {
    tabs.forEach((t) => t.setAttribute("aria-current", t.hash === `#${id}` ? "true" : "false"));
    // Back at the hero, the tour window returns to its first screen, ready for the first chapter.
    const shot = shots.find((s) => s.dataset.for === id) || shots[0];
    shots.forEach((s) => s.classList.toggle("on", s === shot));
    slide();
  };
  const seen = new IntersectionObserver((entries) => {
    entries.forEach((e) => e.isIntersecting && show(e.target.id));
  }, { rootMargin: "-45% 0px -50% 0px" });
  document.querySelectorAll(".hero[id], .chapter").forEach((c) => seen.observe(c));
  if (ink) {
    slide();
    addEventListener("resize", slide);
    document.fonts?.ready.then(slide);
  }

  // The YouTube player loads only once the poster is clicked, from the no-cookie domain.
  document.querySelectorAll("a.play[data-video]").forEach((a) => {
    a.addEventListener("click", (e) => {
      e.preventDefault();
      const frame = document.createElement("iframe");
      frame.src = `https://www.youtube-nocookie.com/embed/${a.dataset.video}?autoplay=1&rel=0&cc_load_policy=1&hl=vi`;
      frame.title = "Video giới thiệu CourseFlow";
      frame.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
      frame.referrerPolicy = "strict-origin-when-cross-origin";
      frame.allowFullscreen = true;
      a.replaceWith(frame);
      frame.focus();
    });
  });

  const langs = [...document.querySelectorAll(".lang a")];
  if (langs.length) {
    const tocs = [...document.querySelectorAll("aside ol[lang]")];
    const mark = (id) => {
      langs.forEach((a) => a.setAttribute("aria-current", a.hash === `#${id}` ? "true" : "false"));
      tocs.forEach((o) => (o.hidden = o.lang !== id));
    };
    mark("vi");
    const read = new IntersectionObserver((entries) => {
      entries.forEach((e) => e.isIntersecting && mark(e.target.id));
    }, { rootMargin: "-30% 0px -60% 0px" });
    document.querySelectorAll("article[id]").forEach((a) => read.observe(a));
  }

  document.querySelectorAll("[data-copy]").forEach((b) => {
    b.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(b.previousElementSibling.textContent);
        b.textContent = "Đã chép";
      } catch {
        b.textContent = "Bôi đen để chép";
      }
      setTimeout(() => (b.textContent = "Chép"), 2000);
    });
  });
})();
