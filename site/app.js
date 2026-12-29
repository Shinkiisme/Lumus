"use strict";

function chooseDownload() {
  const ua = navigator.userAgent;
  const primary = document.querySelector("#download");
  if (/iPhone|iPad|iPod/i.test(ua) || (/Macintosh/i.test(ua) && navigator.maxTouchPoints > 1)) {
    primary.href = "#iphone";
    primary.querySelector("span").textContent = "Google Calendar";
    primary.setAttribute("aria-label", "Google Calendar trên iPhone và iPad");
    primary.querySelector("use").setAttribute("href", "#i-arrow");
    return;
  }
  let platform;
  if (/Android/i.test(ua)) platform = "android";
  else if (navigator.userAgentData?.mobile || /Mobile|Phone/i.test(ua)) return;
  else if (/Windows NT/i.test(ua)) platform = "windows";
  else if (/Macintosh/i.test(ua) && navigator.maxTouchPoints < 2) platform = "macos";
  else if (/Linux|X11/i.test(ua) && !(navigator.maxTouchPoints && innerWidth < 820)) platform = "linux-cmd";
  const row = document.getElementById("os-" + platform);
  if (!row) return;
  primary.href = row.querySelector(".button").href;
  primary.querySelector("span").textContent = "Tải cho " + row.querySelector("summary").textContent;
  row.open = true;
}

// Tapered polygons from the course block prototype, recalculated only on resize.
function hatch(width, height) {
  const a = 62 * Math.PI / 180, dx = Math.cos(a), dy = -Math.sin(a);
  const nx = -dy, ny = dx;
  let path = "";
  for (let s = -5.8; s < nx * width + ny * height + 5.8; s += 5.8) {
    const from = Math.max(-nx*s/dx, (height-ny*s)/dy) - 4;
    const to = Math.min((width-nx*s)/dx, -ny*s/dy) + 4;
    if (to <= from) continue;
    const count = Math.max(4, Math.floor((to-from)/16));
    const left = [], right = [];
    let max = 0;
    for (let i = 0; i <= count; i++) {
      const t = from + (to-from)*i/count, x = nx*s + dx*t, y = ny*s + dy*t;
      const u = Math.max(0, Math.min(1, (x/width*.8 + y/height*.2 - .4)/.6));
      const k = 1.75 * u**1.3 / 2;
      max = Math.max(max, 2*k);
      left.push((x+nx*k).toFixed(1) + " " + (y+ny*k).toFixed(1));
      right.push((x-nx*k).toFixed(1) + " " + (y-ny*k).toFixed(1));
    }
    if (max > .14) path += "M" + left.concat(right.reverse()).join("L") + "Z";
  }
  return path;
}

function tryToday(sample) {
  const blocks = new ResizeObserver(entries => {
    for (const {target} of entries) {
      const w = target.clientWidth, h = target.clientHeight;
      const svg = target.querySelector("svg");
      if (!w || !h) continue;
      svg.setAttribute("viewBox", [0, 0, w, h].join(" "));
      svg.firstChild.setAttribute("d", hatch(w, h));
    }
  });
  document.querySelectorAll(".course").forEach(block => {
    block.insertAdjacentHTML("beforeend", '<svg aria-hidden="true"><path/></svg>');
    blocks.observe(block);
  });

  const dom = sample.querySelector("#dom");
  const hint = sample.querySelector(".hint");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const eyes = dom.querySelector(".mat"), mouth = dom.querySelector(".mom");
  function expression(group, state) {
    for (const part of group.children) part.style.display = part.dataset.m === state ? "" : "none";
  }
  function say(text) {
    hint.textContent = text;
  }
  dom.hidden = false;
  expression(eyes, "mo");
  expression(mouth, "phang");
  say("Thử đánh dấu một bài để cho Đóm ăn.");
  let busy = false, blink;
  dom.addEventListener("click", () => {
    if (busy) return;
    clearTimeout(blink);
    expression(eyes, "to");
    say(["Đóm bảo “nhột”", "Đóm bảo “ủa?”", "Đóm đang bận đứng."][Math.floor(Math.random()*3)]);
    if (!reduced.matches) dom.animate({transform:["none","scale(1.2,.66)","scale(.92,1.12)","none"]},380);
    blink = setTimeout(() => expression(eyes,"mo"),420);
  });
  // The prototype looks towards the pointer and blinks a moment after a poke.
  window.addEventListener("pointermove", event => {
    if (busy || reduced.matches || event.pointerType === "touch") return;
    const rect = dom.getBoundingClientRect();
    if (rect.bottom < 0 || rect.top > innerHeight) return;
    const x = event.clientX - rect.left - rect.width/2, y = event.clientY - rect.top - rect.height/2;
    const d = Math.max(90, Math.hypot(x,y));
    eyes.style.transform = `translate(${7*x/d}px,${5*y/d}px)`;
    mouth.style.transform = `translate(${4*x/d}px,${3*y/d}px)`;
  }, {passive:true});

  async function eat(tick) {
    busy = true;
    const a = tick.getBoundingClientRect(), b = dom.getBoundingClientRect();
    // Stay above both task titles, including when the second one is checked.
    const heading = sample.querySelector("h2").getBoundingClientRect();
    const goal = heading.right - 49;
    const x = goal - b.left - b.width/2;
    const y = heading.bottom - b.bottom + 4;
    const flight = ["none", `translate(${x*.5}px,${y*.5-50}px) rotate(-12deg)`, `translate(${x}px,${y}px)`];
    const wings = [...dom.querySelectorAll(".c1,.c2")].map((wing,i) =>
      wing.animate({transform:["none",`rotate(${i ? -26 : 26}deg)`]}, {duration:65,direction:"alternate",iterations:Infinity}));
    const crumb = tick.cloneNode();
    const box = sample.getBoundingClientRect();
    crumb.classList.add("flying");
    crumb.style.left = a.left-box.left+"px";
    crumb.style.top = a.top-box.top+"px";
    sample.append(crumb);
    const fly = dom.animate({transform:flight},{duration:345,fill:"forwards",easing:"ease-in-out"});
    try {
      await fly.finished;
      expression(mouth, "ha");
      const up = heading.top - a.top - 22;
      await crumb.animate({transform:["none", `translateY(${up}px) scale(.85)`,
        `translate(${goal-a.left-12}px,${up}px) scale(.25)`]},210).finished;
      crumb.remove();
      for (const m of ["phang","o","phang","o","phang"]) {
        expression(mouth,m);
        await new Promise(resolve => setTimeout(resolve,85));
      }
      fly.reverse();
      await fly.finished;
    } finally {
      fly.cancel();
      crumb.remove();
      wings.forEach(wing => wing.cancel());
      busy = false;
      expression(mouth,"phang");
    }
  }
  for (const task of sample.querySelectorAll(".task")) {
    task.disabled = false;
    const time = task.querySelector("time"), due = time.textContent;
    task.onclick = () => {
      const done = task.getAttribute("aria-pressed") === "false";
      task.setAttribute("aria-pressed", done);
      time.textContent = done ? "Hoàn tác" : due;
      say(done ? "Đã đánh dấu trên máy. Bài chưa được gửi lên Courses." : "Đã hoàn tác. Đóm lại đói rồi.");
      if (done && !busy && !reduced.matches) eat(task.querySelector(".tick"));
    };
  }
  const screen = document.querySelector(".screen");
  screen.querySelector("img").addEventListener("load", event => { screen.href = event.target.currentSrc; });
  if (screen.querySelector("img").currentSrc) screen.href = screen.querySelector("img").currentSrc;
}

function tryDay() {
  const day = document.querySelector(".day");
  const live = day.querySelector(".live");
  const clock = document.getElementById("clock");
  const slider = day.querySelector(".needle");
  const courses = day.querySelectorAll("[data-start]");
  const tasks = day.querySelectorAll(".task");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const hm = minutes => [Math.floor(minutes / 60), minutes % 60].map(n => String(n).padStart(2, "0")).join(":");

  function render() {
    day.querySelector(".stills").hidden = !reduced.matches;
    live.hidden = reduced.matches;
    if (reduced.matches) {
      day.classList.remove("night");
      return;
    }
    const now = clock.valueAsNumber;
    day.classList.toggle("night", now >= 1080);
    day.classList.toggle("sleeping", now >= 1320);
    slider.style.left = (now - clock.min) / (clock.max - clock.min) * 100 + "%";
    slider.querySelector("time").textContent = hm(now);
    const changed = now >= 560;
    live.querySelector("em").hidden = !changed;
    day.querySelector("#room").textContent = changed ? "E202" : "E105";
    let next;
    for (const course of courses) {
      const start = Number(course.dataset.start), end = Number(course.dataset.end);
      course.hidden = now >= end;
      if (course.hidden) continue;
      course.querySelector("span").textContent = (now >= start ? "Đang học, đến " : hm(start) + " đến ") + hm(end);
      next ??= course;
    }
    day.querySelector(".gold").hidden = !!next;
    let message = "Hôm nay hết tiết rồi";
    if (next) {
      const {start, end} = next.dataset;
      const left = (now >= start ? end : start) - now;
      const h = Math.floor(left / 60), m = left % 60;
      message = "Còn " + [h && h + " giờ", m && m + " phút"].filter(Boolean).join(" ");
    }
    day.querySelector("#remaining").textContent = message;
    tasks[0].hidden = now >= 1170;
    tasks[1].hidden = now >= 1240;
    tasks[2].hidden = !tasks[1].hidden;
    const current = next || day.querySelector(".gold");
    clock.setAttribute("aria-valuetext", [hm(now), message, current.innerText, tasks[2].hidden ? "" : "Bạn đã nộp hết"].join(" "));
  }
  clock.oninput = render;
  reduced.addEventListener("change", render);
  render();
}

function tryPost() {
  const decision = document.querySelector(".decision");
  const [add, skip] = decision.children;
  const status = decision.nextElementSibling;
  decision.hidden = false;
  function update(text) {
    status.textContent = text;
    status.nextElementSibling.hidden = text !== "Đã lưu hạn.";
    add.textContent = text ? "Hoàn tác" : "Thêm hạn";
    skip.hidden = !!text;
    add.focus({preventScroll:true});
  }
  add.onclick = () => update(skip.hidden ? "" : "Đã lưu hạn.");
  skip.onclick = () => update("Đã bỏ qua.");
}

function tryReading() {
  const room = document.querySelector(".room");
  const undo = room.querySelector("button");
  const changed = room.querySelector("em"), number = room.querySelector("b");
  const note = room.querySelector("p"), words = note.textContent;
  undo.hidden = false;
  undo.onclick = () => {
    const back = !changed.hidden;
    changed.hidden = back;
    number.textContent = back ? "E105" : "E202";
    note.textContent = back ? "Đã hoàn tác, lịch trở lại E105." : words;
    undo.textContent = back ? "Xem lại từ đầu" : "Hoàn tác";
  };

  const makeup = document.querySelector(".makeup");
  const choices = makeup.querySelector(".decision");
  const [add, skip] = choices.children;
  const status = makeup.querySelector("[role=status]"), waiting = status.textContent;
  choices.hidden = false;
  function decide(text) {
    status.textContent = text || waiting;
    add.textContent = text ? "Hoàn tác" : "Thêm vào lịch";
    skip.hidden = !!text;
  }
  add.onclick = () => decide(skip.hidden ? "" : "Đã thêm vào lịch.");
  skip.onclick = () => { decide("Đã bỏ qua."); add.focus(); };

  const review = document.querySelector(".review");
  const file = review.querySelector(".files li + li");
  const attach = review.querySelector(".add");
  const verdict = review.querySelector(".verdict p");
  const confirm = review.querySelector("input"), send = review.querySelector(".send");
  attach.hidden = false;
  attach.onclick = () => {
    file.hidden = !file.hidden;
    attach.textContent = file.hidden ? "Thêm BaoCao.pdf" : "Bỏ BaoCao.pdf";
    verdict.textContent = verdict.textContent.replace(/^[^:]+/, file.hidden ? "Chưa thấy đủ định dạng" : "Đã thấy định dạng liên quan");
    confirm.checked = false;
    confirm.onchange();
  };
  confirm.onchange = () => {
    send.disabled = !confirm.checked;
    review.querySelector(".sent").textContent = "";
  };
  send.onclick = () => { review.querySelector(".sent").textContent = "Trang này chỉ để thử, không gửi bài đi đâu."; };
}

function tryNews() {
  const article = document.querySelector(".reader article");
  const remind = article.querySelector("button"), row = article.querySelector(".task");
  const status = article.querySelector("[role=status]");
  remind.hidden = false;
  remind.onclick = () => {
    row.hidden = !row.hidden;
    remind.textContent = row.hidden ? "Nhắc tôi" : "Hoàn tác";
    status.textContent = row.hidden ? "Đã bỏ lời nhắc." : "Đã thêm lời nhắc 17:00 ngày 04/01.";
  };
}

// The follow-up only makes sense after the first news question.
function tryAsk() {
  const chat = document.querySelector(".chat");
  const bar = document.querySelector(".suggest");
  const turns = Object.fromEntries([...chat.children].map(turn => [turn.dataset.turn, turn]));
  turns.fees.hidden = turns.before.hidden = true;
  bar.hidden = false;
  const [fees, before] = bar.children;
  for (const button of bar.children) {
    button.onclick = () => {
      turns[button.dataset.ask].hidden = false;
      button.hidden = true;
      if (button === fees) before.hidden = false;
      (before.hidden ? chat : before).focus({preventScroll: true});
    };
  }
  chat.tabIndex = -1;
}

function playFilm() {
  const video = document.querySelector("video");
  const chapters = document.querySelector(".chapters");
  const buttons = [...chapters.children];
  const start = document.querySelector(".player button");
  chapters.hidden = false;
  start.hidden = false;
  video.controls = false;
  const play = at => {
    const seek = () => { video.currentTime = at; };
    if (video.readyState) seek();
    else video.onloadedmetadata = seek;
    start.hidden = true;
    video.controls = true;
    video.play().catch(() => video.focus());
  };
  start.onclick = () => {
    play(0);
    video.focus({preventScroll:true});
  };
  for (const button of buttons) {
    button.onclick = () => play(Number(button.dataset.at));
  }
  video.ontimeupdate = () => {
    const current = buttons.filter(button => button.dataset.at <= video.currentTime).pop();
    for (const button of buttons) button.setAttribute("aria-current", String(button === current));
  };
}

function openSection() {
  const section = document.getElementById(location.hash.slice(1));
  const details = section?.closest("details");
  if (details && !details.open) {
    details.open = true;
    details.scrollIntoView();
  }
}

const sample = document.querySelector(".sample");
if (sample) {
  chooseDownload();
  tryToday(sample);
  tryDay();
  tryPost();
  tryReading();
  tryNews();
  tryAsk();
  playFilm();
  document.querySelectorAll('a[href="#iphone"]').forEach(link => {
    link.onclick = () => { document.querySelector("#iphone").open = true; };
  });
  openSection();
  window.addEventListener("hashchange", openSection);
  document.querySelectorAll("[data-copy]").forEach(button => {
    button.hidden = false;
    button.onclick = async () => {
      try {
        await navigator.clipboard.writeText(button.previousElementSibling.textContent);
        button.textContent = "Đã chép";
      } catch {
        button.textContent = "Bôi đen để chép";
      }
      setTimeout(() => button.textContent = "Chép", 2000);
    };
  });
} else {
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      const lang = entry.target.lang;
      document.querySelectorAll(".lang a").forEach(a => a.setAttribute("aria-current", String(a.lang === lang)));
      document.querySelectorAll("aside ol").forEach(ol => ol.hidden = ol.lang !== lang);
    }
  }, {rootMargin: "-30% 0px -60% 0px"});
  document.querySelectorAll("article[lang]").forEach(article => observer.observe(article));
}
