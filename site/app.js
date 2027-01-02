"use strict";

const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const phone = matchMedia("(max-width: 680px)");

function theme() {
  const root = document.documentElement, system = matchMedia("(prefers-color-scheme: dark)");
  let chosen;
  try { chosen = localStorage.theme; } catch {}
  function show() {
    const dark = chosen ? chosen === "dark" : system.matches;
    root.dataset.theme = dark ? "dark" : "light";
    document.querySelectorAll("source[data-dark]").forEach(source => { source.media = dark ? "all" : "not all"; });
    document.querySelectorAll('meta[name="theme-color"]').forEach(meta => { meta.content = dark ? "#0f1218" : "#ffffff"; });
  }
  document.querySelectorAll(".theme,[data-theme-switch]").forEach(button => {
    button.hidden = false;
    button.onclick = () => {
      chosen = root.dataset.theme === "dark" ? "light" : "dark";
      try { localStorage.theme = chosen; } catch {}
      show();
    };
  });
  system.addEventListener("change", show);
  show();
}

function chooseDownload() {
  const ua = navigator.userAgent;
  const primary = document.querySelector("#download"), words = primary.querySelector("span");
  if (/iPhone|iPad|iPod/i.test(ua) || (/Macintosh/i.test(ua) && navigator.maxTouchPoints > 1)) {
    primary.href = "#iphone";
    primary.querySelector("svg").remove();
    words.textContent = "Xem hạn trên iPhone";
    return;
  }
  let platform;
  if (/Android/i.test(ua)) platform = "android";
  else if (navigator.userAgentData?.mobile || /Mobile|Phone/i.test(ua)) return;
  else if (/Windows NT/i.test(ua)) platform = "windows";
  else if (/Macintosh/i.test(ua)) platform = "macos";
  else if (/Linux|X11/i.test(ua) && !(navigator.maxTouchPoints && innerWidth < 820)) platform = "linux-cmd";
  const row = document.getElementById("os-" + platform);
  if (!row) return;
  const button = row.querySelector(".button");
  primary.href = button.href;
  words.textContent = "Tải cho " + row.dataset.name;
  button.classList.remove("quiet");
  row.parentElement.prepend(row);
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

function hatchBlocks() {
  const blocks = new ResizeObserver(entries => {
    for (const {target} of entries) {
      const w = target.clientWidth, h = target.clientHeight, svg = target.querySelector(".lines");
      if (!w || !h) continue;
      svg.setAttribute("viewBox", [0, 0, w, h].join(" "));
      svg.firstChild.setAttribute("d", hatch(w, h));
    }
  });
  document.querySelectorAll(".hatched").forEach(block => {
    block.insertAdjacentHTML("beforeend", '<svg class="lines" aria-hidden="true"><path/></svg>');
    blocks.observe(block);
  });
}

function expression(group, state) {
  for (const part of group.children) part.style.display = part.dataset.m === state ? "" : "none";
}

// The window: real pictures of the app, with buttons where the app has them.
// Every position is a share of the picture: 1280 by 700 on a computer, 1080 by 2424 on a phone.
const VIEWS = {
  home: {desk: "win-today", phone: "android-today", text: "<b>Hôm nay.</b> Buổi kế tiếp ở phòng nào, còn bao lâu, và những bài phải nộp."},
  deadline: {desk: "win-deadline", phone: "android-deadline", text: "<b>Deadline.</b> Bài từ Courses và Classroom xếp theo ngày. Bạn nộp bài Courses ngay trong Lumus."},
  calendar: {desk: "win-calendar", phone: "android-week", text: "<b>Lịch.</b> Cả tuần học, lịch thi và hạn nộp dưới từng ngày."},
  subjects: {desk: "win-subjects", phone: "android-subjects", text: "<b>Môn học.</b> Tài liệu, bài tập và buổi học kế tiếp của từng môn."},
  news: {desk: "win-news", phone: "android-news", text: "<b>Tin trường.</b> Chia theo chủ đề, tin sắp hết hạn nằm trên. Bấm Nhắc tôi để giữ hạn."},
  search: {desk: "win-search", text: "<b>Tìm kiếm.</b> Nhập tên bài để tìm trong danh sách deadline."},
  chat: {desk: "win-chat", phone: "android-chat", text: "<b>Hỏi Lumus.</b> Gõ hoặc nói để hỏi lịch, dời buổi học hay đặt lời nhắc."},
  inbox: {desk: "win-inbox", text: "<b>Thông báo.</b> Tài liệu mới, đổi phòng, điểm và những hạn sắp tới."},
  settings: {desk: "win-settings", text: "<b>Cài đặt.</b> Tất cả nằm trong một màn hình. Không thích Đóm thì tắt ở đây."},
};
const TABS = [[32.6, 7], [40.3, 7], [47.3, 4.8], [52.5, 7.8], [60.2, 8.4]];
const TOOLS = [88.2, 91.8, 95.4];
const TICKS = [[4.77, 64.8], [4.77, 73.9]];

function lumusWindow() {
  const app = document.getElementById("app"), spots = app.querySelector(".spots");
  const status = document.querySelector(".caption [role=status]");
  const dom = app.querySelector(".dom"), eyes = dom.querySelector(".mat"), mouth = dom.querySelector(".mom");
  const tabs = [...spots.querySelectorAll(".tab")], tools = [...spots.querySelectorAll(".tool:not(.ask)")], ticks = [...spots.querySelectorAll(".tick")];
  const desk = app.querySelector(".desk-view picture"), hand = app.querySelector(".phone-view picture");
  const close = spots.querySelector(".close-chat");
  let view = "home", previous = "home", busy = false, blink;

  function place() {
    tabs.forEach((tab, i) => {
      const [left, width] = phone.matches ? [1.6 + i * 19.35, 19.35] : TABS[i];
      tab.style.left = left + "%";
      tab.style.width = width + "%";
    });
    tools.forEach((tool, i) => {
      tool.style.left = TOOLS[i] - 1.775 + "%";
    });
    close.hidden = view !== "chat";
    ticks.forEach((tick, i) => {
      tick.style.left = TICKS[i][0] - 1.3 + "%";
      tick.style.top = `calc(${TICKS[i][1]}% - 1.3cqw)`;
    });
    // The phone pictures already have Đóm in them, and the Settings picture has Đóm switched off.
    dom.hidden = phone.matches || view === "settings";
    const onLine = view === "home" || view === "chat";
    dom.style.left = (onLine ? 37 : view === "news" || view === "subjects" ? 69.9 : 72.8) + "%";
    dom.style.top = onLine ? "calc(24.1% - 4.32cqw)" : "calc(5.2% - 2.35cqw)";
  }
  const files = name => [`/assets/app/${name}-dark.webp?v=19`, `/assets/app/${name}.webp?v=19`];
  function paint(picture, name) {
    const [dark, light] = files(name);
    picture.querySelector("source").srcset = dark;
    picture.querySelector("img").src = light;
    picture.querySelector("img").alt = status.textContent;
  }
  function show(name) {
    view = name;
    app.dataset.view = name;
    status.innerHTML = VIEWS[name].text;
    paint(desk, VIEWS[name].desk);
    if (VIEWS[name].phone) paint(hand, VIEWS[name].phone);
    spots.querySelectorAll("[data-view]").forEach(b => b.setAttribute("aria-pressed", String(b.dataset.view === name)));
    place();
  }
  spots.querySelectorAll("[data-view]").forEach(button => {
    button.onclick = () => {
      if (view !== "chat") previous = view;
      show(button.dataset.view);
      if (view === "chat" && phone.matches) close.focus({preventScroll: true});
    };
    button.onpointerenter = () => {
      if (phone.matches) return;
      new Image().src = files(VIEWS[button.dataset.view].desk)[document.documentElement.dataset.theme === "dark" ? 0 : 1];
    };
  });
  close.onclick = () => {
    show(phone.matches && !VIEWS[previous].phone ? "home" : previous);
    spots.querySelector(".ask").focus({preventScroll: true});
  };
  phone.addEventListener("change", () => { if (!VIEWS[view].phone) show("home"); else place(); });
  spots.hidden = false;
  document.querySelector(".caption .try").hidden = false;
  place();

  // Đóm
  expression(eyes, "mo");
  expression(mouth, "phang");
  dom.onclick = () => {
    if (busy) return;
    clearTimeout(blink);
    expression(eyes, "to");
    status.textContent = ["Đóm bảo “nhột”.", "Đóm bảo “ủa?”.", "Đóm đang bận đứng.", "Đóm không biết gì đâu, đừng hỏi."][Math.floor(Math.random() * 4)];
    if (!reduced.matches) dom.animate({transform: ["none", "scale(1.2,.66)", "scale(.92,1.12)", "none"]}, 380);
    blink = setTimeout(() => expression(eyes, "mo"), 420);
  };
  addEventListener("pointermove", event => {
    if (busy || reduced.matches || event.pointerType === "touch") return;
    const rect = dom.getBoundingClientRect();
    if (!rect.width || rect.bottom < 0 || rect.top > innerHeight) return;
    const x = event.clientX - rect.left - rect.width / 2, y = event.clientY - rect.top - rect.height / 2;
    const d = Math.max(90, Math.hypot(x, y));
    eyes.style.transform = `translate(${7*x/d}px,${5*y/d}px)`;
  }, {passive: true});

  async function eat(tick) {
    busy = true;
    const frame = app.getBoundingClientRect(), from = tick.getBoundingClientRect(), to = dom.getBoundingClientRect();
    const crumb = document.createElement("i");
    crumb.className = "crumb";
    crumb.style.left = (from.left + from.width / 2 - frame.left) / frame.width * 100 - .8 + "%";
    crumb.style.top = from.top + from.height / 2 - frame.top - frame.width * .008 + "px";
    app.append(crumb);
    expression(eyes, "to");
    expression(mouth, "ha");
    const x = to.left + to.width / 2 - from.left - from.width / 2, y = to.top + to.height * .62 - from.top - from.height / 2;
    try {
      await crumb.animate({transform: ["none", `translate(${x*.5}px,${y - 50}px)`, `translate(${x}px,${y}px) scale(.3)`]}, {duration: 620, easing: "cubic-bezier(.3,.1,.5,1)"}).finished;
      crumb.remove();
      for (const m of ["phang", "o", "phang", "o", "phang"]) {
        expression(mouth, m);
        await new Promise(resolve => setTimeout(resolve, 90));
      }
    } finally {
      crumb.remove();
      expression(eyes, "mo");
      expression(mouth, "phang");
      busy = false;
    }
  }
  ticks.forEach(tick => {
    tick.onclick = () => {
      const done = tick.getAttribute("aria-pressed") !== "true";
      tick.setAttribute("aria-pressed", String(done));
      status.textContent = !done ? "Đã hoàn tác. Đóm lại đói rồi."
        : ticks.every(t => t.getAttribute("aria-pressed") === "true") ? "Xong hết bài hôm nay. Đóm no rồi."
        : "Đã đánh dấu xong, Đóm ăn mất một mẩu. Bài chưa được gửi lên Courses đâu nhé.";
      if (done && !busy && !reduced.matches) eat(tick);
    };
  });
}

function requestDemo() {
  const example = document.querySelector(".example");
  const [agree, edit, cancel] = example.querySelectorAll("button");
  const status = example.querySelector("[role=status]"), field = example.querySelector("input");
  const hours = example.querySelector("[data-hours]"), label = field.parentElement;
  const card = example.querySelector(".hatched");
  const initial = hours.textContent;
  example.querySelector(".choose").hidden = false;
  function reset(message) {
    field.value = field.defaultValue;
    hours.textContent = initial;
    label.hidden = true;
    card.hidden = edit.hidden = cancel.hidden = false;
    agree.textContent = "Đồng ý";
    agree.onclick = confirmChange;
    status.textContent = message;
    agree.focus({preventScroll: true});
  }
  function confirmChange() {
    if (!label.hidden && !field.reportValidity()) return;
    status.textContent = "Đã đổi Kỹ năng mềm sang thứ Sáu, " + hours.textContent + ".";
    label.hidden = card.hidden = edit.hidden = cancel.hidden = true;
    agree.textContent = "Hoàn tác";
    agree.onclick = () => reset("Đã hoàn tác. Buổi học trở về 12:40 hôm nay.");
  }
  agree.onclick = confirmChange;
  edit.onclick = () => {
    label.hidden = false;
    edit.hidden = true;
    field.focus();
    status.textContent = "Chọn giờ mới rồi bấm Đồng ý để đổi lịch mẫu.";
  };
  field.oninput = () => {
    if (!field.validity.valid) return;
    const end = new Date(field.valueAsNumber + 150 * 60000).toISOString().slice(11, 16);
    hours.textContent = field.value + " đến " + end;
  };
  cancel.onclick = () => {
    label.hidden = card.hidden = edit.hidden = cancel.hidden = true;
    agree.textContent = "Thử lại";
    agree.onclick = () => reset("Chưa đổi lịch.");
    status.textContent = "Đã bỏ qua. Buổi học vẫn bắt đầu lúc 12:40 hôm nay.";
    agree.focus({preventScroll: true});
  };
}

function messages() {
  const said = [...document.querySelectorAll(".said")];
  const open = chosen => said.forEach(button => {
    const on = button === chosen;
    button.setAttribute("aria-expanded", String(on));
    button.nextElementSibling.hidden = !on;
  });
  said.forEach((button, i) => {
    const does = button.nextElementSibling;
    does.id = "ket-qua-" + i;
    button.disabled = false;
    button.setAttribute("aria-controls", does.id);
    button.onclick = () => {
      open(button);
      button.scrollIntoView({block: "nearest"});
    };

    const status = does.querySelector("[role=status]"), choose = does.querySelector(".choose");
    const [first, skip] = choose.children, label = first.textContent;
    choose.hidden = false;
    if (!skip) {
      const old = does.querySelector("em"), room = does.querySelector("b");
      first.onclick = () => {
        const back = !old.hidden;
        old.hidden = back;
        room.textContent = back ? "E105" : "E202";
        status.textContent = back ? does.dataset.undone : does.dataset.done;
        first.textContent = back ? "Đổi lại sang E202" : label;
      };
      return;
    }
    const settle = text => {
      status.textContent = text || does.dataset.undone;
      does.classList.toggle("waiting", text !== does.dataset.done);
      first.textContent = text ? "Hoàn tác" : label;
      first.classList.toggle("quiet", !!text);
      skip.hidden = !!text;
      first.focus({preventScroll: true});
    };
    first.onclick = () => settle(skip.hidden ? "" : does.dataset.done);
    skip.onclick = () => settle(does.dataset.skip);
  });
  open(said[0]);
}

function fileCheck() {
  const row = document.querySelector("[data-more]"), button = row.querySelector("button"), status = document.querySelector(".check [role=status] b");
  const words = row.querySelector("span");
  const show = attached => {
    words.textContent = attached ? "BaoCao.pdf" : "Thiếu báo cáo";
    button.textContent = attached ? "Bỏ ra" : "Thêm tệp";
    status.textContent = attached ? "Đã thấy định dạng liên quan" : "Chưa thấy đủ định dạng";
    button.onclick = () => show(!attached);
  };
  button.hidden = false;
  show(false);
}

function film() {
  const video = document.querySelector("video"), chapters = document.querySelector(".chapters");
  const buttons = [...chapters.children], start = document.querySelector(".player button");
  chapters.hidden = start.hidden = false;
  video.controls = false;
  const play = at => {
    const seek = () => { video.currentTime = at; };
    if (video.readyState) seek();
    else video.onloadedmetadata = seek;
    start.hidden = true;
    video.controls = true;
    video.play().catch(() => video.focus());
  };
  start.onclick = () => { play(0); video.focus({preventScroll: true}); };
  video.onclick = () => { if (!start.hidden) start.click(); };
  buttons.forEach(button => {
    button.onclick = () => {
      play(Number(button.dataset.at));
      video.scrollIntoView({block: "nearest"});
    };
  });
  video.ontimeupdate = () => {
    const current = buttons.filter(button => button.dataset.at <= video.currentTime).pop();
    buttons.forEach(button => button.setAttribute("aria-current", String(button === current)));
  };
}

function copyCommands() {
  document.querySelectorAll("[data-copy]").forEach(button => {
    button.hidden = false;
    button.onclick = async () => {
      try {
        await navigator.clipboard.writeText(button.previousElementSibling.textContent);
        button.textContent = "Đã chép";
      } catch {
        button.textContent = "Bôi đen để chép";
      }
      setTimeout(() => { button.textContent = "Chép"; }, 2000);
    };
  });
}

// The page already states a number that holds; this only raises it, in round hundreds.
async function downloads() {
  const shown = document.getElementById("downloads");
  try {
    const reply = await fetch("/api/downloads");
    const hundreds = Math.floor((await reply.json()).total / 100) * 100;
    if (hundreds > Number(shown.textContent)) shown.textContent = hundreds.toLocaleString("vi-VN");
  } catch {}
}

// Links such as #iphone and #os-linux open the answer they point at.
function openTarget() {
  const target = document.getElementById(location.hash.slice(1));
  const details = target?.closest("details") || target?.querySelector("li > details");
  if (details && !details.open) {
    details.open = true;
    target.scrollIntoView();
  }
}

theme();
if (document.getElementById("app")) {
  chooseDownload();
  hatchBlocks();
  lumusWindow();
  requestDemo();
  messages();
  fileCheck();
  film();
  copyCommands();
  downloads();
  openTarget();
  addEventListener("hashchange", openTarget);
} else {
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      const lang = entry.target.lang;
      document.querySelectorAll(".lang a").forEach(a => a.setAttribute("aria-current", String(a.lang === lang)));
      document.querySelectorAll("aside ol").forEach(ol => { ol.hidden = ol.lang !== lang; });
    }
  }, {rootMargin: "-30% 0px -60% 0px"});
  document.querySelectorAll("article[lang]").forEach(article => observer.observe(article));
}
