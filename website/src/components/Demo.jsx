// The product demo: the app's real overlay (pill, "kaun sa?" card, preview) over a team chat,
// then the owner accepting on their own laptop. Markup and timing ported from the standalone demo;
// the animation is imperative on purpose (one timeline, classes toggled in order), owned by this component.
import { useEffect, useRef } from 'react'
import './demo.css'

const W = 1100, H = 640, CW = 380

export default function Demo({ title }) {
  const box = useRef(null)
  const stageRef = useRef(null)

  // scale the fixed-size stage to its box; narrow boxes get the compact (phone) design
  useEffect(() => {
    const el = box.current, stage = stageRef.current
    const fit = () => {
      const compact = el.clientWidth < 640
      stage.classList.toggle('compact', compact)
      const w = compact ? CW : W
      const s = Math.min(el.clientWidth / w, el.clientHeight / H)
      stage.style.transform = `translate(${(el.clientWidth - w * s) / 2}px, ${(el.clientHeight - H * s) / 2}px) scale(${s})`
    }
    const ro = new ResizeObserver(fit); ro.observe(el); fit()
    return () => ro.disconnect()
  }, [])

  useEffect(() => {
    const root = stageRef.current, stage = root
    const $ = id => root.querySelector('#' + id)
    const pill = $('pill'), ptext = $('ptext')
    let instant = false, dead = false
    // every wait checks whether the component is gone, so an unmount ends the loop
    const sleep = ms => instant ? Promise.resolve() : new Promise((ok, stop) => setTimeout(() => dead ? stop(new Error('unmounted')) : ok(), ms))

    function state(s){ pill.className = 'pill ' + s; }
    function step(n){ [...$('rail').children].forEach((el, i) => { el.classList.toggle('on', i === n); el.classList.toggle('done', i < n); }); }
    async function say(text){ // the pill's words change by fading through, never a hard swap
      if (instant) { ptext.textContent = text; return; }
      ptext.style.opacity = 0; await sleep(180); ptext.textContent = text; ptext.style.opacity = 1;
    }
    async function speak(text, cps = 28){ // words arrive as they are heard
      if (instant) { ptext.textContent = text; return; }
      ptext.textContent = '';
      for (const w of text.split(' ')) { ptext.textContent += (ptext.textContent ? ' ' : '') + w; await sleep(1000 * (w.length + 1) / cps); }
    }
    async function show(el, on){
      if (on) { el.classList.add('mount'); if (!instant) await sleep(20); el.classList.add('on'); }
      else { el.classList.remove('on'); if (!instant) await sleep(350); el.classList.remove('mount'); }
    }
    function options(list){
      $('options').innerHTML = list.map((o, i) => `<div class="opt"><span class="num">${i + 1}</span>${o[0]}${o[1] ? `<small>· ${o[1]}</small>` : ''}</div>`).join('');
    }
    function pick(i){ $('options').children[i].classList.add('pick'); }

    const beats = [
      async () => { // reset: everything back to the resting pill
        state('idle'); ptext.textContent = ''; step(-1);
        for (const id of ['options','card']) { $(id).classList.remove('on','mount'); }
        ['hot','who','incoming','newMsg','state'].forEach(id => $(id).classList.remove('on'));
        $('send').classList.remove('ok'); $('sendTxt').textContent = 'Send'; $('sendKb').style.display = '';
        $('accept').classList.remove('ok'); $('accept').textContent = 'Accept';
        await sleep(800);
      },
      async () => { // 1 hold the hotkey and speak
        step(0);
        $('hot').classList.add('on'); $('key').classList.add('down');
        await sleep(300);
        state('listen');
        await speak('Abhinav ko bolo staging deploy kar de, 2 ghante me check karna');
        await sleep(350);
        $('key').classList.remove('down'); $('hot').classList.remove('on');
      },
      async () => { // 2 two Abhinavs: it asks which one
        step(1);
        state('ask'); await say('2 Abhinav hain, kaun sa?');
        options([['Abhinav Sharma', 'abhinav.s@acme.co'], ['Abhinav Gupta', 'abhinav.g@acme.co']]);
        await show($('options'), true);
        await sleep(1300);
        state('listen'); await speak('Sharma');
        pick(0);
        await sleep(700);
      },
      async () => { // 2b no group said: his groups, listed
        state('ask'); await say('Abhinav ko kis group me tag karun? Ya DM?');
        if (!instant) { $('options').classList.remove('on'); await sleep(220); }
        options([['#devops'], ['#acme-team'], ['#release'], ['DM']]);
        $('options').classList.add('on');
        await sleep(1500);
        state('listen'); await speak('Pehla');
        pick(0);
        await sleep(650);
      },
      async () => { // 3 preview
        step(2);
        state('think'); await say('');
        await show($('options'), false);
        await sleep(250);
        await show($('card'), true);
        state('ask'); await say('Bhej doon?');
        await sleep(1400);
        state('listen'); await speak('Haan');
        await sleep(300);
        $('send').classList.add('press'); await sleep(140); $('send').classList.remove('press');
      },
      async () => { // 4 sent: it lands in #devops with the tag
        step(3);
        $('send').classList.add('ok'); $('sendTxt').textContent = 'Sent'; $('sendKb').style.display = 'none';
        state('sent'); await say('Sent to #devops');
        await sleep(500);
        await show($('card'), false);
        $('newMsg').classList.add('on');
        await sleep(1200);
      },
      async () => { // 5 the owner hears it and accepts
        step(4);
        state('idle');
        $('who').classList.add('on'); $('incoming').classList.add('on');
        await sleep(2200);
        $('accept').classList.add('press'); await sleep(140); $('accept').classList.remove('press');
        $('accept').classList.add('ok'); $('accept').textContent = 'Accepted';
        await sleep(500);
        $('state').classList.add('on');
        await sleep(2600);
      },
      async () => { // the card is dismissed, the thread settles: the cause of the reset
        $('incoming').classList.remove('on'); $('who').classList.remove('on');
        await sleep(900);
        $('newMsg').classList.remove('on');
        await sleep(700);
      },
    ];

    const POSTER = 6 // the accepted handoff: the whole story on one frame
    const q = new URLSearchParams(location.search)
    ;(async () => {
      try {
        const still = q.has('beat') ? +q.get('beat') : (matchMedia('(prefers-reduced-motion: reduce)').matches ? POSTER : null)
        if (still !== null) {
          instant = true; stage.classList.add('instant')
          for (let i = 0; i <= still; i++) await beats[i]()
          return
        }
        for (;;) for (const b of beats) await b()
      } catch { /* unmounted mid-beat */ }
    })()
    return () => { dead = true }
  }, [])

  return (
    <div className="nemo-demo" ref={box} role="img" aria-label={title}>
      <div className="stage" ref={stageRef}>
        <div className="win" aria-hidden="true">
          <div className="tb"><i/><i/><i/></div>
          <div className="body">
            <div className="side">
              <div className="ws"><span className="wl">A</span><b>Acme</b></div>
              <div className="sec">Channels</div>
              <div className="ch"><span className="h">#</span>acme-team</div>
              <div className="ch on"><span className="h">#</span>devops</div>
              <div className="ch"><span className="h">#</span>release</div>
              <div className="ch"><span className="h">#</span><span className="b l"></span></div>
              <div className="ch"><span className="h">#</span><span className="b l" style={{maxWidth:'70px'}}></span></div>
              <div className="sec">Direct messages</div>
              <div className="ch"><span className="av" style={{width:'18px',height:'18px',borderRadius:'5px',background:'#c9b2a0'}}></span><span className="b l"></span></div>
              <div className="ch"><span className="av" style={{width:'18px',height:'18px',borderRadius:'5px',background:'#9fb6c9'}}></span><span className="b l" style={{maxWidth:'80px'}}></span></div>
              <div className="ch"><span className="av" style={{width:'18px',height:'18px',borderRadius:'5px',background:'#adc4a3'}}></span><span className="b l" style={{maxWidth:'60px'}}></span></div>
            </div>
            <div className="main">
              <div className="hd"><b># devops</b><small>9 members</small>
                <div className="people"><i style={{background:'#c9b2a0'}}/><i style={{background:'#9fb6c9'}}/><i style={{background:'#adc4a3'}}/></div></div>
              <div className="msgs">
                <div className="m"><div className="av" style={{background:'#9fb6c9'}}></div><div className="c"><div className="b" style={{width:'22%'}}></div><div className="b l" style={{width:'78%'}}></div><div className="b l" style={{width:'46%'}}></div></div></div>
                <div className="m"><div className="av" style={{background:'#adc4a3'}}></div><div className="c"><div className="b" style={{width:'18%'}}></div><div className="b l" style={{width:'64%'}}></div></div></div>
                <div className="m"><div className="av" style={{background:'#c9b2a0'}}></div><div className="c"><div className="b" style={{width:'26%'}}></div><div className="b l" style={{width:'86%'}}></div><div className="b l" style={{width:'58%'}}></div></div></div>
                <div id="newMsg"><div className="m"><div className="av" style={{background:'#ff6a3d'}}>R</div><div className="c">
                  <div className="n">Riya<span>now</span></div>
                  <div className="txt"><span className="mention">@Abhinav Sharma</span> Staging deploy kar do.</div>
                  <div className="via"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.4"><rect x="4" y="1" width="4" height="6.5" rx="2"/><path d="M2.5 6a3.5 3.5 0 0 0 7 0M6 9.5V11"/></svg>Sent by voice with Nemo · check in 2h</div>
                  <div className="state" id="state"><i/>Accepted by Abhinav · “5 baje tak”</div>
                </div></div></div>
              </div>
              <div className="composer"><div className="b l"></div></div>
            </div>
          </div>
        </div>

        <div className="rail" id="rail">
          <div className="step"><span className="k">1</span><span>Hold <b>⌥ Space</b>, speak</span></div>
          <div className="step"><span className="k">2</span>Nemo asks, never guesses</div>
          <div className="step"><span className="k">3</span>Preview, then send</div>
          <div className="step"><span className="k">4</span>Lands, tagged</div>
          <div className="step"><span className="k">5</span>Owner answers</div>
        </div>

        <div className="who" id="who">On Abhinav's laptop</div>
        <div className="incoming" id="incoming">
          <div className="top"><img src="/nemo-icon.svg" alt=""/>Nemo</div>
          <b>Riya · #devops</b>
          <p>Staging deploy kar do.</p>
          <div className="speak"><div className="wave" style={{height:'14px'}}><i style={{background:'var(--accent)',height:'4px'}}/><i style={{background:'var(--accent)',height:'10px'}}/><i style={{background:'var(--accent)',height:'14px'}}/><i style={{background:'var(--accent)',height:'8px'}}/><i style={{background:'var(--accent)',height:'12px'}}/></div>Reading it aloud</div>
          <div className="answers"><span className="abtn dark" id="accept">Accept</span><span className="abtn">Busy</span><span className="abtn">Done</span></div>
        </div>

        <div className="hot" id="hot"><span className="key" id="key">⌥ Space</span>Hold to talk</div>

        <div className="overlay">
          <div className="options pop" id="options"></div>
          <div className="card pop" id="card">
            <div className="to">To <span className="chip">#devops</span><span className="chip tag">@Abhinav Sharma</span></div>
            <div className="meta"><span data-i="◷">Check in 2h</span></div>
            <div className="msg">Staging deploy kar do.</div>
            <div className="row">
              <div className="seg"><span>English</span><span className="sel">Hinglish</span><span>हिंदी</span><span>اردو</span></div>
              <div className="send" id="send"><span id="sendTxt">Send</span><span className="kb" id="sendKb">⏎</span></div>
            </div>
          </div>
          <div className="pill idle" id="pill">
            <div className="wave"><i/><i/><i/><i/><i/><i/><i/></div>
            <div className="spin"></div>
            <div className="check"><svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="#fff" strokeWidth="2"><path d="M2.5 6.2 5 8.5l4.5-5"/></svg></div>
            <div className="ptext" id="ptext"></div>
          </div>
        </div>
      </div>
    </div>
  )
}
