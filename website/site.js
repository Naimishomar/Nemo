// Nemo website: sticky nav, reveal on scroll, the "asks" stage, language tabs, platform detection.
const $ = s => document.querySelector(s);
const $$ = s => [...document.querySelectorAll(s)];

const nav = $('#nav');
if (nav) {
  const stick = () => nav.classList.toggle('stuck', scrollY > 8);
  addEventListener('scroll', stick, { passive: true }); stick();
}

const io = new IntersectionObserver(es => es.forEach(e => {
  if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
}), { rootMargin: '0px 0px -8% 0px' });
$$('.reveal').forEach((el, i) => { el.style.transitionDelay = `${(i % 4) * 70}ms`; io.observe(el); });

$$('.yr').forEach(el => el.textContent = new Date().getFullYear());

// ---- "It asks before it guesses": each example shows the app's own question card ----
const wave = '<span class="ui-wave"><i></i><i></i><i></i><i></i><i></i><i></i><i></i></span>';
const opts = (list, pick) => `<div class="ui-opts">${list.map((o, i) =>
  `<div class="ui-opt${i === pick ? ' pick' : ''}"><b>${i + 1}</b>${o[0]}${o[1] ? ` <small>· ${o[1]}</small>` : ''}</div>`).join('')}</div>`;
const ASKS = [
  { q: '2 Abhinav hain, kaun sa?', o: [['Abhinav Sharma', 'abhinav.s@acme.co'], ['Abhinav Gupta', 'abhinav.g@acme.co']] },
  { q: 'Abhinav ko kis group me tag karun? Ya DM?', o: [['#devops'], ['#acme-team'], ['#release'], ['DM']] },
  { q: 'Sabko kis group me bolun?', o: [['#general'], ['#engineering'], ['#acme-team'], ['#standup']] },
];
const col = $('#asksCol');
let asked = 0, timer;
function ask(k, user) {
  if (!col) return;
  asked = k;
  $$('#asksList li').forEach(li => li.classList.toggle('on', +li.dataset.k === k));
  const a = ASKS[k];
  col.querySelectorAll(':scope > *').forEach(el => el.classList.add('swap'));
  setTimeout(() => {
    col.innerHTML = `${opts(a.o, -1)}<span class="ui-pill ask">${wave}${a.q}</span>`;
    const kids = [...col.children];
    kids.forEach(el => el.classList.add('swap'));
    setTimeout(() => kids.forEach(el => el.classList.remove('swap')), 30);
    // the answer arrives: the picked option lights up
    setTimeout(() => col.querySelector('.ui-opt')?.classList.add('pick'), 1400);
  }, col.children.length ? 260 : 0);
  clearInterval(timer);
  if (!user) timer = setInterval(() => ask((asked + 1) % ASKS.length), 4200);
}
if (col) {
  $$('#asksList li').forEach(li => li.addEventListener('click', () => ask(+li.dataset.k, true)));
  ask(0);
}

// ---- languages ----
const SAID = {
  hinglish: ['Staging deploy kar do. Do ghante me check karungi.', 'ltr'],
  en: ["Please deploy to staging. I'll check back in two hours.", 'ltr'],
  hi: ['स्टेजिंग पर डिप्लॉय कर दो। दो घंटे में देखूँगी।', 'ltr'],
  ur: ['اسٹیجنگ پر ڈیپلائے کر دو۔ دو گھنٹے میں دیکھوں گی۔', 'rtl'],
};
const big = $('#saidBig');
$$('#tabs button').forEach(b => b.addEventListener('click', () => {
  $$('#tabs button').forEach(x => x.classList.toggle('on', x === b));
  big.style.opacity = 0;
  setTimeout(() => { const [t, d] = SAID[b.dataset.l]; big.textContent = t; big.dir = d; big.style.opacity = 1; }, 200);
}));

// ---- download page: say what this visitor's machine is ----
const plat = $('#platform');
if (plat) {
  const ua = navigator.userAgent;
  const mac = /Macintosh|Mac OS X/.test(ua);
  plat.textContent = mac ? 'You are on a Mac. This is the build for you.'
    : /Windows/.test(ua) ? "You're on Windows. Nemo is Mac-only for now; Windows is on the roadmap."
    : /Linux|Android/.test(ua) ? "You're on Linux or Android. Nemo is Mac-only for now."
    : /iPhone|iPad/.test(ua) ? 'Open this page on your Mac to download Nemo.' : '';
}
