// Lays out the printed guide to HUSH from what the game itself says of its things.
//   node make.mjs <facts.json> <folder of pictures> <folder of fonts> <where to put it>
// README.md says how to get each of them.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';
import { createRequire } from 'node:module';

const [factsAt, pictures, fonts, out] = process.argv.slice(2);
const facts = JSON.parse(readFileSync(factsAt));
mkdirSync(`${out}/fonts`, { recursive: true });
mkdirSync(`${out}/pics`, { recursive: true });
for (const f of ['black', 'text', 'text-italic', 'slim', 'dot']) copyFileSync(`${fonts}/${f}.woff2`, `${out}/fonts/${f}.woff2`);

// ---- words ------------------------------------------------------------------------------

const NAMES = ['Hesk', 'Merrin', 'Tavi', 'Bram', 'Olla', 'Ness', 'Vale', 'Arden', 'Pell', 'Joss', 'Tam', 'Odd', 'Rook', 'Vex', 'Orin', 'Mae', 'Wren', 'Lowmarch', 'Mothwood', 'Winterglass', 'Miremaw', 'Hush', 'Sister', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday', 'I', 'W'];
const NAMED = new RegExp(`\\b(${NAMES.join('|')})\\b`, 'gi');
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
/** The game speaks in capitals. A page of it would be shouting. */
const nice = s => esc(s.toLowerCase().replace(NAMED, w => w === 'odd' || w === 'hush' || w === 'sister' ? w : NAMES.find(n => n.toLowerCase() === w.toLowerCase()))
  .replace(/(^|[.!?…]["']?\s+|^["'])([a-z])/g, (_, a, b) => a + b.toUpperCase()).replace(/\bsister pell\b/gi, 'Sister Pell').replace(/^sister\b/, 'Sister')).replace(/'/g, '’');
const SMALL = new Set(['of', 'the', 'a', 'an', 'to', 'in', 'on', 'and', 'for', 'at', 'with', 'who', 'is', 'it', 'as', 'by', 'not', 'one']);
const title = s => esc(s.toLowerCase().split(' ').map((w, i) => i && SMALL.has(w) ? w : w.replace(/(^|-)([a-z])/g, (_, a, b) => a + b.toUpperCase())).join(' ')).replace(/'/g, '’');
/** The guide's own words are written as they are printed. */
const own = s => esc(s).replace(/'/g, '’');
const COUNT = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen', 'twenty'];
const TENS = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];
const many = n => COUNT[n] ?? (n < 100 ? TENS[Math.floor(n / 10)] + (n % 10 ? `-${COUNT[n % 10]}` : '') : String(n));
const Many = n => many(n).replace(/^./, c => c.toUpperCase());
const W = facts.words;
const n1 = x => String(Math.round(x * 10) / 10);
const n2 = x => x.toFixed(2);
const pct = x => `${Math.round(x * 100)}%`;
const perks = list => `<p class="perks">${list.map(p => `<span>${nice(p)}</span>`).join('')}</p>`;
/** One after another in a line, but for what is nothing yet. */
const listed = list => list.filter(p => !/(^|\D)0( |%)/.test(p)).map((p, i) => i ? nice(p).replace(/^./, c => c.toLowerCase()) : nice(p)).join(', ');
const by = (list, name) => list.find(x => x.name === name) ?? (() => { throw new Error(`nothing is called ${name}`); })();

// ---- icons: all of them on one sheet ----------------------------------------------------

const ACROSS = 20, DOTS = 12, SCALE = 6;
const sheet = [];
const icon = (pic, more = '') => {
  if (!pic) return '';
  const key = pic.join('');
  let i = sheet.findIndex(s => s.key === key);
  if (i < 0) i = sheet.push({ key, pic }) - 1;
  return `<span class="ic chip" style="--x:${i % ACROSS};--y:${Math.floor(i / ACROSS)};${more}"></span>`;
};
const png = (w, h, data) => {
  const chunk = (kind, body) => { const b = Buffer.concat([Buffer.from(kind), body]); const o = Buffer.alloc(b.length + 8); o.writeUInt32BE(body.length); b.copy(o, 4); o.writeUInt32BE(crc32(b), b.length + 4); return o; };
  const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 6;
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) data.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
};
const saveSheet = () => {
  const cell = DOTS * SCALE, w = ACROSS * cell, h = Math.ceil(sheet.length / ACROSS) * cell, data = Buffer.alloc(w * h * 4);
  sheet.forEach(({ pic }, i) => {
    const [ox, oy] = [(i % ACROSS) * cell, Math.floor(i / ACROSS) * cell];
    for (let y = 0; y < cell; y++) for (let x = 0; x < cell; x++) {
      const at = Math.floor(x / SCALE) * 8;
      Buffer.from(pic[Math.floor(y / SCALE)].slice(at, at + 8), 'hex').copy(data, ((oy + y) * w + ox + x) * 4);
    }
  });
  writeFileSync(`${out}/icons.png`, png(w, h, data));
};

// ---- pictures ---------------------------------------------------------------------------

const missing = [];
const shot = (name, more = '', alt = '') => {
  if (!existsSync(`${pictures}/${name}.jpg`)) { missing.push(name); return `<div class="shot" ${more}></div>`; }
  copyFileSync(`${pictures}/${name}.jpg`, `${out}/pics/${name}.jpg`);
  return `<img class="shot" src="pics/${name}.jpg" alt="${alt}" ${more}>`;
};

// ---- marks, and the score of a fight ----------------------------------------------------

const MARK = {
  Ring: ['R', (x, y, r) => `<circle class="R" cx="${x}" cy="${y}" r="${r - 1}"/>`],
  Diamond: ['D', (x, y, r) => `<path class="D" d="M${x} ${y - r}L${x + r} ${y}L${x} ${y + r}L${x - r} ${y}Z"/>`],
  Triangle: ['T', (x, y, r) => `<path class="T" d="M${x} ${y - r}L${x + r} ${y + r * 0.8}H${x - r}Z"/>`],
  Dart: ['A', (x, y, r) => `<path class="A" d="M${x - r} ${y - r * 0.7}L${x + r} ${y}L${x - r} ${y + r * 0.7}L${x - r * 0.4} ${y}Z"/>`],
};
const mark = kind => `<svg class="mark" viewBox="0 0 20 20">${MARK[kind][1](10, 10, 8)}</svg>`;
/** Every blow where it falls in time, along a line: the longer the gap, the longer to wait. */
const score = (moves, width = 560) => {
  const LONG = 40, GAP = 22;
  let x = 4, s = '';
  for (const move of moves) {
    s += `<path d="M${x} 7V27" stroke="currentColor" stroke-width="1.6"/>`;
    const from = x;
    for (const m of move) {
      x += Math.max(m.after * LONG, 19);
      s += MARK[m.mark][1](x, 17, 7.5) + `<text x="${x}" y="37" text-anchor="middle">${n2(m.after)}</text>`;
    }
    s = `<path d="M${from} 17H${x}" stroke="currentColor" stroke-opacity=".35"/>` + s;
    x += GAP;
  }
  return `<svg class="score" viewBox="0 0 ${Math.max(width, x)} 40" preserveAspectRatio="xMinYMid meet">${s}</svg>`;
};

// ---- pages ------------------------------------------------------------------------------

const pages = [];
let section = '';
const page = (body, kind = '', id = '') => pages.push(`<section class="page ${kind}" ${id && `id="${id}"`} data-sec="${section}">${body}</section>`);
/** As many pages as it takes: items are poured in one at a time by the page itself, below. */
const flow = (head, items, { cols = 2, kind = '', id = '', again = '', fill = '' } = {}) =>
  pages.push(`<section class="page flow ${kind}" ${id && `id="${id}"`} data-sec="${section}" data-again="${again}" ${fill && `data-fill="${shot(fill, '', '').match(/src="([^"]+)"/)?.[1] ?? ''}"`}><div class="head">${head}</div><div class="cols c${cols}">${items.join('')}</div></section>`);
const chapter = (name, picture, lead, id) => { section = name; page(`${shot(picture)}<div class="on"><h1>${name}</h1><p class="lead">${lead}</p></div>`, 'night open', id); };
const item = (name, body, { pic, side } = {}) => `<div class="it">${pic ? icon(pic) : ''}<div>${side ? `<span class="side">${side}</span>` : ''}<h3>${name}</h3>${body}</div></div>`;

const SEALED = new Set(['THE OTHER HESK', 'MAE, TONGUE-CUTTER', 'THE FIRST SLEEPER', 'MIREMAW', 'THE FIFTH DELVER', 'THE STRAW KING']);
const DEEP = new Set(['LOWMARCH BELOW', 'THE HUSH']);

// Cover.
page(`${shot('big_Redhand')}<div class="fade"></div><div class="name">Hush</div><p class="sub">The Lowmarch Almanac. Everything known about the stair, and some things that should not be.</p>
<div class="low"><p class="big">Dress for the dark</p><ul><li>${facts.suits.length} suits of armour, from sacking to dread</li><li>All ${facts.foes.length - 1} foes and every blow they have</li><li>${Many(W.builds.length)} builds that work</li><li>The last pages are sealed. Leave them so</li></ul></div>`, 'cover');

const CONTENTS = [
  ['start', 'First Night', 'Controls, marks, your way about, and not dying.'], ['deeper', 'Further Down', 'How it gets worse, and what guardians do about it.'],
  ['people', 'Who You Are', `${Many(facts.peoples.length)} peoples, ${many(facts.callings.length)} callings, their arts.`], ['builds', 'Twelve Ways', 'A build for every calling.'],
  ['skills', 'The Seven Branches', `All ${facts.branches.flatMap(b => b.skills).length} skills, drawn as they grow.`], ['arms', 'In the Hand', `${Many(facts.arms.length)} weapons, and what goes in the other one.`],
  ['suits', 'Dress for the Dark', 'Every suit, every piece, and what they do together.'], ['named', 'Things With Names', `The ${facts.named.length} that exist once.`],
  ['spells', 'Said Out Loud', 'Spells, charms and the gifts of the dark.'], ['down', 'The Way Down', 'Place by place: who lives there, and how they fight.'],
  ['strangers', 'What Walks', 'Wanderers, and strange nights.'], ['doors', 'Three Doors', 'What is behind each, streaks and wagers.'], ['vigil', 'The Endless Vigil', 'How deep can you get? Nights, goals, rewards.'], ['choices', 'Somebody Asks', `All ${facts.events.length} meetings, and what each answer brings.`],
  ['town', 'Lowmarch', 'The town, its people, its prices and their troubles.'], ['friends', 'Together', 'Two to four of you.'], ['tips', 'Said at the Well', 'Advice from those who came back.'], ['sealed', 'The Sealed Pages', 'Secrets, answers, endings.'],
];
section = 'Contents';
page(`<h1 style="margin-bottom:5mm">What is in it</h1><p class="lead">Nobody in Lowmarch has dreamed for a year. Under the well there is a stair, and at the bottom of the stair, they say, there is a bell. Four went down to see. The rope came up empty. Now they are sending you.</p>
<ul class="toc">${CONTENTS.map(([id, name, what]) => `<li><span class="n" data-page="${id}"></span><a href="#${id}"><h3>${name}</h3><p>${what}</p></a></li>`).join('')}</ul>
<div class="box" style="margin-top:auto"><p><b>How to use it.</b> Everything up to the red page is safe to read before you play: it tells you what things do, not what they mean. After the red page nothing is. Numbers are the game’s own, taken from it as this was printed.</p></div>`);

// First night.
chapter('First Night', 'place_1', 'It is a game about timing, light and breath, in that order. Here is all of it that you need before you go down.', 'start');
const HANDS = [['Walk', 'W A S D', 'Left stick'], ['Look', 'Mouse', 'Right stick'], ...facts.hands.slice(4).map(h => [nice(h.does).replace(' (or heavy while blocking)', ''), button(h.keys), button(h.pad)])];
page(`<h2>The first six lessons</h2><div class="grid" style="grid-template-columns:1fr 1fr">${W.start.map(s => `<div><h3 style="margin-bottom:1.5mm">${own(s.name)}</h3><p>${own(s.what)}</p></div>`).join('')}</div>
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:5mm">${[['ui_mark', 'Spark mites, coming. Let them come.'], ['ui_block', 'Shield up. Raise it late, and it costs nothing.']].map(([p, c]) => `<div>${shot(p, 'style="height:44mm"')}<p class="cap">${c}</p></div>`).join('')}</div>
<div class="box" style="margin-top:auto;padding:3mm 4mm"><h3>Hands</h3><div class="grid tight" style="grid-template-columns:1fr 1fr;gap:0 8mm">${[0, 1].map(half => `<table><tr><th>To</th><th>Keys, mouse</th><th>Controller</th></tr>${HANDS.filter((_, i) => i % 2 === half).map(([a, b, c]) => `<tr><td>${a}</td><td class="n">${b}</td><td class="n">${c}</td></tr>`).join('')}</table>`).join('')}</div></div>`);
const T = facts.timing;
page(`<h2>Reading the marks</h2><p class="lead">Every blow in the game is told by a mark over the head of whatever is about to deal it. It closes as the blow comes. When it shuts, it lands. There are ${many(W.marks.length)}.</p>
${W.marks.map(m => [m.mark, own(m.name), own(m.what)]).map(([k, a, b]) => `<div class="friendrow" style="grid-template-columns:18mm 1fr"><svg viewBox="0 0 20 20" style="width:16mm">${MARK[k][1](10, 10, 8)}</svg><div><h3>${a}</h3><p>${b}</p></div></div>`).join('')}
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:6mm"><div class="box"><h3>How long you have</h3><table>${[['A dodge lasts', T.dodge], ['Nothing touches you for the first', T.safe], ['A clean dodge: start it within', T.clean], ['A perfect block: raise it within', T.perfect], ['The answer after either stays ready', T.answer]].map(([a, b]) => `<tr><td>${a}</td><td class="n">${n2(b)} s</td></tr>`).join('')}</table><p class="small" style="margin-top:2mm">Too quick? Settings, The Fight, Time to Answer. It changes nothing else, and nobody is told.</p></div>
<div class="box"><h3>Reading a score</h3><p>In these pages a foe’s blows are written like music. Each upright line begins one move. The marks follow in order, and the number under each is the seconds you wait for it.</p><div style="margin:3mm 0">${score([[{ mark: 'Ring', after: 0.75 }, { mark: 'Ring', after: 0.75 }], [{ mark: 'Triangle', after: 1.1 }]], 250)}</div><p>So: block, block, breathe, get out of the way.</p></div></div>
${shot('ui_gore', 'style="flex:1;min-height:0;margin-top:6mm"')}`);
const rows = list => list.map(s => `<div class="friendrow"><h3>${own(s.name)}</h3><p>${own(s.what)}</p></div>`).join('');
page(`${shot('ui_map').replace('class="shot"', 'class="shot bleed" style="height:92mm"')}<h2>Finding your way</h2><p class="lead">Nobody has to be lost who does not want to be.</p>${rows(W.ways)}${shot('ui_fight', 'style="flex:1;min-height:0;margin-top:5mm"')}`);
flow('<h2>The rest of it, plainly</h2>', facts.help.map(h => item(title(h.name), h.lines.map(l => `<p>${keys(l)}</p>`).join(''))), { again: 'The rest of it, plainly', fill: 'place_7' });
function keys(l) {
  const spot = { walk: ['WASD', 'left stick'], look: ['mouse', 'right stick'] };
  return nice(l).replace(/\{(\w+)\}/g, (_, k) => { const h = facts.hands.find(h => h.id === k); const [a, b] = spot[k] ?? [button(h.keys), button(h.pad)]; return `<b class="dot red">${a} / ${b}</b>`; });
}
function button(s) { return s.replace(/, THEN .*/, ', then map').replace('LSHIFT', 'Left shift').replace('MOUSE1', 'Left mouse').replace('MOUSE2', 'Right mouse').replace('MOUSE3', 'Middle mouse').replace(/\b(?!WASD)[A-Z]{3,}/g, w => w[0] + w.slice(1).toLowerCase()).replace(/ and /i, ' + ').replace(/, AT .*/, ''); }

// Further down.
section = 'Further Down';
page(`<h2>It gets worse</h2><p class="lead">Everything has more life and more bite on every floor. That is only arithmetic. Every three floors it also learns something, and that is what kills people.</p>
<div class="wide"><table><tr><th>From floor</th><th>What changes</th><th>Strike at once</th><th>Second blow</th><th>Stand open</th><th>Marks close</th><th>They wait</th><th>Walk</th></tr>${facts.depths.map(d => `<tr><td class="n red" style="font-size:15pt">${d.from}</td><td>${d.warning ? nice(d.warning) : 'One at a time, and polite about it.'}</td><td class="n">${d.at_once}</td><td class="n">${d.once_more ? pct(d.once_more) : 'never'}</td><td class="n">${pct(d.open)}</td><td class="n">${pct(1 / d.wind)}</td><td class="n">${pct(d.patience)}</td><td class="n">${pct(d.pace)}</td></tr>`).join('')}</table></div>
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:7mm"><div><h3>What to change, and when</h3><p style="margin-top:1.5mm"><b>By the fourth</b> have a shield or a buckler in one of your sets. Two will come at once, and you cannot dodge both.</p><p style="margin-top:1.5mm"><b>By the seventh</b> stop answering the first blow. Wait the half second. If no new ring opens, it is yours.</p><p style="margin-top:1.5mm"><b>By the thirteenth</b> fight in doorways, and own something that hits more than one.</p><p style="margin-top:1.5mm"><b>By the nineteenth</b> have four pieces of one suit, at least. It is what they are for.</p></div>
<div><h3>What does not change</h3><p style="margin-top:1.5mm">No mark ever closes faster than a hand can answer it. The order of a foe’s blows never changes either: a ghoul on the twenty-eighth floor does what it did on the second, sooner, and with friends.</p><p style="margin-top:1.5mm">And what you find gets better with every floor. The deep is where dread things are.</p></div></div>
${shot('place_22', 'style="flex:1;min-height:0;margin-top:7mm"')}`, '', 'deeper');

page(`${shot('ui_stand').replace('class="shot"', 'class="shot bleed" style="height:88mm"')}<h2>Nearer and nearer</h2><p class="lead">Each place has somebody who keeps it. This is how one gets to them.</p>${rows(W.nearer)}`, 'night');
page(`<h2>Before the whole room</h2><p class="lead">What a guardian does when it wants everybody to see. What lights up on the floor is about to be struck. A shield stops none of it. Each has one of these at first, two when it is hurt, and all of its own near the end.</p>
<div class="grid" style="grid-template-columns:1fr 1fr;gap:5mm 7mm;flex:1;min-height:0;grid-auto-rows:1fr">${W.feats.map(f => `<div style="display:flex;flex-direction:column;min-height:0">${shot(`feat_${f.id}`, 'style="flex:1;min-height:0"')}<h3 style="margin-top:2mm">${own(f.name)}</h3><p style="margin-top:.8mm">${own(f.seen)}</p><p class="green" style="margin-top:.8mm">${own(f.answer)}</p></div>`).join('')}</div>`, 'night');

// People.
chapter('Who You Are', 'big_Crowfather', `${Many(facts.peoples.length)} peoples and ${many(facts.callings.length)} callings. A people is a small kindness that lasts. A calling is how you mean to fight, and one great thing you can do.`, 'people');
page(`<h2>${Many(facts.peoples.length)} peoples</h2><div class="grid" style="grid-template-columns:1fr 1fr 1fr">${facts.peoples.map(p => `<div><h3>${title(p.name)}</h3><p style="margin:1mm 0">${nice(p.about)}</p>${perks(p.perks)}</div>`).join('')}</div>
<h2 style="margin-top:9mm">The art</h2><p class="lead">Every calling has one. The bar marked ART fills as you fight: clean dodges and perfect blocks fill it fastest, being hurt fills it too. Nothing can touch you while you draw it, so it is a way out as well as a way through.</p>
<div class="wide"><table><tr><th>Calling</th><th>Its art</th><th>What it does</th></tr>${facts.callings.map(c => `<tr><td><b>${title(c.name)}</b></td><td>${title(c.art.name)}</td><td>${c.art.does.map(d => nice(d)).join('. ')}.</td></tr>`).join('')}</table></div>`);
flow(`<h2>${Many(facts.callings.length)} callings</h2>`, facts.callings.map(c => `<div class="it" style="display:block;padding-bottom:4mm"><h3 style="font-size:19pt">${title(c.name)}</h3><p>${nice(c.about)}</p>${perks(c.perks)}<p class="small" style="margin-top:1mm">Begins with ${c.arms.map(a => a.toLowerCase()).join(' and ')}, ${c.off.toLowerCase()}, and the spells ${c.spells.map(title).join(' and ')}. Grows along ${title(c.branch)}. Starts in ${title(c.suit)}, badly kept.</p><p class="tale" style="margin-top:1mm">${title(c.art.name)}: ${nice(c.art.about)}</p></div>`), { again: 'The callings', fill: 'back_Crowfather' });

// Builds.
section = 'Twelve Ways';
flow(`<h2>${Many(W.builds.length)} builds that work</h2><p class="lead">One for each calling. They are places to begin, not laws. The best build is the one whose mistakes you can live with. The skills are in the order you can learn them.</p>`, W.builds.map(b => {
  by(facts.callings, b.calling); const suit = by(facts.suits, b.suit);
  const known = facts.branches.flatMap(x => x.skills); b.skills.forEach(s => by(known, s));
  return `<div class="build"><h3>${own(b.name)}</h3><p class="dot red">${title(b.calling)}</p><p class="with">${nice(b.hand)}${b.other ? ` and ${b.other.toLowerCase().replace(/'/g, '’')}` : ', in both hands'}. ${title(suit.name)}, all seven.<br>${b.skills.map(title).join(', ')}.</p><p>${own(b.play)}</p><p class="tale">${own(b.care)}</p></div>`;
}), { id: 'builds', again: 'Builds that work', fill: 'big_Drowned' });

// Skills.
section = 'The Seven Branches';
facts.branches.forEach((b, i) => {
  const rows = Math.max(...b.skills.map(s => s.at[1])) + 1;
  const mid = s => [10 + s.at[0] * 20, (s.at[1] + 0.5) * 100 / rows];
  const lines = b.skills.flatMap(s => s.needs.map(n => { const [x, y] = mid(s), [u, v] = mid(by(b.skills, n)); return `<path d="M${u} ${v}L${x} ${y}" stroke="currentColor" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`; })).join('');
  page(`<h2 style="font-size:46pt">${title(b.name)}</h2><p class="lead">${nice(b.about)} ${i ? '' : 'Start at the top. Not one of these is a number: each is a new thing to do. A line is what has to come first. The two dark ones at the end shut each other out. One skill comes with your calling, and every level is a point for another.'}</p>
  <div class="tree" style="grid-template-rows:repeat(${rows},1fr);align-content:stretch"><svg viewBox="0 0 100 100" preserveAspectRatio="none">${lines}</svg>${b.skills.map(s => `<div class="sk ${s.bars ? 'last' : ''}" style="grid-column:${s.at[0] + 1};grid-row:${s.at[1] + 1};align-self:center"><h3>${title(s.name)}</h3>${s.perks.map(p => `<div>${nice(p)}</div>`).join('')}<div class="tale">${nice(s.about)}</div>${s.bars ? `<div>Not with ${title(s.bars)}</div>` : ''}</div>`).join('')}</div>`, '', i ? '' : 'skills');
});

// Arms.
chapter('In the Hand', 'foe_HollowSquire', `Two hands, two sets, ${many(facts.arms.length)} weapons. Each has a string with a last blow of its own, and a heavy blow that does something else.`, 'arms');
const WAY = { Right: '→', Left: '←', Thrust: '↑', Over: '↓', Up: '↗', Spin: '↻', Slam: '⇓', Shot: '•' };
flow(`<h2>${Many(facts.arms.length)} weapons</h2><p class="lead">The arrows are the string: → and ← across, ↑ a thrust, ↓ from above, ↗ from below, ↻ all the way round, ⇓ into the ground, • let fly.</p>`, facts.arms.map(a => `<div class="it" style="padding:2.8mm 0">${icon(a.picture, '--z:16mm')}<div><h3 style="font-size:17pt">${title(a.name)}</h3><p>${nice(a.about)}</p><table style="margin-top:1mm"><tr><td>Harm a second</td><td class="n">${n1(a.each_second)}</td><td>Breath a blow</td><td class="n">${n1(a.breath)}</td></tr><tr><td>Reach</td><td class="n">${n1(a.reach)} m</td><td>Hands</td><td class="n">${a.two_hands ? 'two' : 'one'}</td></tr></table><p class="small" style="margin-top:1mm">String <b>${a.string.map(s => WAY[s.path]).join(' ')}</b>${a.string.at(-1).does ? `, the last ${nice(a.string.at(-1).does).replace(/^./, c => c.toLowerCase())}` : ''}. Heavy ${a.heavy.does || 'hits hard'}.${a.element ? ` Always ${title(a.element).toLowerCase()}.` : ''}</p></div></div>`), { again: 'Weapons', fill: 'ui_fight' });
flow('<h2>The other hand, and what is written on things</h2>', [
  ...facts.held.map(h => item(title(h.name), `<p>${nice(h.about)}</p><p class="small"><b>At first:</b> ${listed(h.first)}.<br><b>At its best:</b> ${listed(h.last)}.</p>`, { pic: h.picture })),
  `<div class="it"><div><h3>What it is made of</h3><p>The word before a thing’s name is what it is made of, and so how deep it comes from. Worst to best: ${facts.stuff.map(s => s.toLowerCase()).join(', ')}.</p></div></div>`,
  ...facts.traits.map(t => item(title(t.name), perks(t.perks), { side: t.arms && t.worn ? 'arms, armour' : t.arms ? 'arms' : 'armour' })),
], { cols: 3, again: 'Traits', fill: 'foe_OwlKnight' });

// Suits.
chapter('Dress for the Dark', 'big_Quiet', `Nine places to put armour: head, face, shoulders, body, cloak, hands, belt, legs and feet. ${Many(facts.suits.length)} suits to fill them with. Two, four and seven pieces of the same suit do something together, so you can wear one whole, or parts of two or three.`, 'suits');
const STATES = [['Wretched', 'Rusted, muddy, torn. It is something.'], ['Worn', 'Used, and looked after now and then.'], ['Fine', 'As it was made to be. No rust.'], ['Dread', 'Something has got into it. It is not dirt that glows.'], ['Named', 'There is one. It is gilt, and it has a story.']];
page(`<h2>From sacking to dread</h2><p class="lead">The same helmet can be a disgrace or a legend. How well a thing is kept changes what it is worth and how it looks, on you and to everyone with you.</p>
<div class="grid" style="grid-template-columns:repeat(5,1fr);gap:3mm">${STATES.map(([a, b], i) => `<div>${shot(`state_${i}`, 'style="height:78mm;object-position:50% 0"')}<h3 style="margin:2mm 0 1mm">${a}</h3><p class="small">${b}</p></div>`).join('')}</div>
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:7mm"><div><h3>Weight</h3><p style="margin:1mm 0 2mm">Every piece is light, middling or heavy. Added up over all nine places, they make you one of three things.</p>${facts.burdens.map(b => `<p style="margin-top:1mm"><b>${title(b.name)}</b></p>${perks(b.perks)}`).join('')}</div>
<div><h3>Each place does its own thing</h3><table style="margin-top:1mm"><tr><th></th><th>Early</th><th>Deep</th></tr>${facts.slots.filter(s => s.name !== 'SHIELD').map(s => `<tr><td><b>${title(s.name)}</b></td><td>${listed(s.first)}</td><td>${listed(s.last)}</td></tr>`).join('')}</table></div></div>
<div class="box" style="margin-top:auto"><p><b>The rack and the dyes.</b> The rack in town keeps whole outfits and changes all nine pieces at once. It dyes cloth, too: ${facts.dyes.slice(1).map(d => d.toLowerCase()).join(', ')}. More are won on the endless vigil. And any piece you have owned can lend its look to another, so nobody has to go down in a sack because the sack is better.</p></div>`);
const suitHtml = s => `<article class="suit">${shot(`suit_${s.id}`)}<div><h2>${title(s.name)}</h2><p>${nice(s.about)}</p><p class="dot dim" style="margin-top:1mm">${title(s.weight)}. From the ${place(s.from)}${s.until < 200 ? `, and gone after the ${place(s.until)}` : ''}.</p><div class="pcs">${s.pieces.map(p => `<div>${icon(p.picture)}<span>${title(p.name)}</span></div>`).join('')}</div><table class="sets">${s.together.map(t => `<tr><td>${t.pieces}</td><td>${t.does.map(nice).join('. ')}.</td></tr>`).join('')}</table></div></article>`;
function place(tier) { const p = facts.places.filter(p => !p.aside)[tier - 1]; return p ? title(p.name).replace(/^The /, '') : 'deep'; }
for (let i = 0; i < facts.suits.length; i += 2) page(facts.suits.slice(i, i + 2).map(suitHtml).join(''));

// Named things.
section = 'Things With Names';
flow(`<h2>Things with names</h2><p class="lead">There is one of each. Most lie somewhere below, and the dark decides which. A few are given for errands, ${many(facts.deeds.length)} only for deeds, which this page will hint at and the sealed ones will explain, and ${many(facts.named.filter(n => n.goal).length)} only on the endless vigil.</p>`, facts.named.map(n => item(title(n.name), `${perks(n.perks)}<p class="tale small">${nice(n.tale)}</p>${n.quest ? `<p class="small green">From the errand ${title(n.quest)}.</p>` : n.deed ? `<p class="small red">${nice(n.deed)}</p>` : n.goal ? `<p class="small red">On the vigil: ${nice(n.goal)}</p>` : ''}`, { pic: n.picture, side: title(n.what) })), { cols: 3, id: 'named', again: 'Things with names', fill: 'ui_you' });

// Spells, charms, gifts.
chapter('Said Out Loud', 'ui_cast', 'Spells are for the moment you do not have breath left. They cost spirit, and striking brings it back.', 'spells');
flow(`<h2>${Many(facts.spells.length)} spells</h2>`, facts.spells.map(s => item(title(s.name), `<p class="perks">${nice(s.does)}${s.element ? `, ${title(s.element).toLowerCase()}` : ''}</p><p class="small">${nice(s.about)}</p>`, { pic: s.picture, side: `${n1(s.cost)} spirit` })), { cols: 3, again: 'Spells', fill: 'ui_cast' });
flow(`<h2>${Many(facts.charms.length)} charms</h2><p class="lead">A charm changes the rules rather than the numbers. Wear the ones that make your worst habit into a plan.</p>`, facts.charms.map(c => item(title(c.name), `${perks(c.perks)}<p class="tale small">${nice(c.about)}</p>${c.quest ? `<p class="small green">From the errand ${title(c.quest)}.</p>` : ''}`, { pic: c.picture })), { cols: 3, again: 'Charms', fill: 'foe_DustNurse' });
flow('<h2>The gifts of the dark</h2><p class="lead">On every floor a hand holds out three. Take one. It lasts until you start down from the town afresh. The ones in red are bargains.</p>', facts.boons.map(b => item(`<span class="${b.bargain ? 'red' : ''}">${title(b.name)}</span>`, `${perks(b.perks)}<p class="tale small">${nice(b.about)}</p>`)), { cols: 3, again: 'Gifts', fill: 'ui_offer' });

// The way down.
chapter('The Way Down', 'foe_Choirless', 'Nine places on the main stair, one under the other, and four that lie to the side. Who lives in each, what they hate, and every blow they have.', 'down');
const foeCard = k => `<article class="foe">${shot(`foe_${k.id}`)}<div><h3>${title(k.name)}</h3><p>${nice(k.beaten)}</p><dl>${[['Takes', `${n1(k.hits)} good hits`], ['Bites for', `${n1(k.bite)}% of a life`], ['Hates', k.weak ? title(k.weak).toLowerCase() : 'nothing much'], ['Stance', n1(k.sturdy)]].map(([a, b]) => `<div><dt>${a}</dt> <dd>${b}</dd></div>`).join('')}</dl>${k.able.length ? `<p class="small dim">It ${k.able.map(able).join(', ')}.</p>` : ''}${score(k.moves[0], 330)}</div></article>`;
function able(a) { return a.replace(/^shelled/, 'has a shell').replace('stone while looked at', 'is stone while you look at it').toLowerCase(); }
const lordPage = (k, where) => page(`${shot(`foe_${k.id}`, '', title(k.name)).replace('class="shot"', 'class="shot face"')}<div class="low"><h2>${title(k.name)}</h2><p class="lead" style="margin-bottom:3mm">${k.entrance ? nice(k.entrance.says) : ''}</p>
<div class="grid" style="grid-template-columns:1.5fr 1fr;margin-bottom:4mm"><p style="font-size:10.4pt"><b>How it is done.</b> ${nice(k.beaten)}</p><table><tr><td>Found in</td><td>${where}</td></tr><tr><td>Hates</td><td>${k.weak ? title(k.weak).toLowerCase() : 'nothing'}</td></tr><tr><td>Takes</td><td>${n1(k.hits)} good hits</td></tr><tr><td>Bites for</td><td>${n1(k.bite)}% of a life</td></tr>${k.able.length ? `<tr><td>It</td><td>${k.able.map(able).join(', ')}</td></tr>` : ''}</table></div>
<div>${k.moves.filter(m => m.length).map((m, i) => `<div class="phase"><span class="dot">${['At first', 'Hurt', 'Near the end'][i]}</span><div>${k.entrance?.feats ? `<p class="small red">${k.entrance.feats.slice(0, [1, 2, 4][i]).map(f => own(W.feats.find(x => x.id === f).name)).join(', ')}</p>` : ''}${score(m, 520)}</div></div>`).join('')}</div></div>`, 'night lord');
const seen = new Set();
const inOrder = [...facts.places.filter(p => !p.aside), ...facts.places.filter(p => p.aside)];
for (const p of inOrder) {
  const [lord] = facts.foes.filter(k => k.name === p.lord), hidden = SEALED.has(p.lord), folk = [...new Set(p.foes)].map(n => by(facts.foes, n)), mine = folk.filter(k => !seen.has(k.name));
  function seenAll() { folk.forEach(k => seen.add(k.name)); }
  seenAll();
  const again = folk.filter(k => !mine.includes(k));
  const cards = mine.map(foeCard);
  const head = `${shot(`place_${p.first}${p.aside ? 'a' : ''}`, 'style="height:62mm"').replace('class="shot"', 'class="shot bleed"')}<h2 style="font-size:40pt">${title(p.name)}</h2><p class="lead" style="margin-bottom:3mm">${p.about ? nice(p.about) : 'There is no sign over this one.'} <span class="dim">${p.aside ? `By the side stair on floor ${p.stair}.` : `Floors ${p.first} to ${p.first + 2}.`}${again.length ? ` ${again.map(k => title(k.name)).join(' and ')} again, too.` : ''}${hidden ? ' Who keeps it is told in the sealed pages.' : ''}</span></p>`;
  flow(head, cards, { cols: 1, kind: 'night', again: title(p.name), fill: `place_${p.first}${p.aside ? 'a' : ''}` });
  if (!hidden) lordPage(lord, title(p.name).replace(/^The /, 'the '));
}

// What walks.
section = 'What Walks';
flow('<h2>What walks</h2><p class="lead">These have no home. You may meet them anywhere, and always at a bad time.</p>', facts.foes.filter(k => k.wanders && !k.lord).map(foeCard), { cols: 1, kind: 'night', id: 'strangers', again: 'What walks', fill: 'place_25' });
for (const n of ['THE TENTH BELL', 'THE COLLECTOR']) lordPage(by(facts.foes, n), 'any floor from the fifth');
page(`<h2>Strange nights</h2><p class="lead">Some floors have something wrong with them. ${Many(W.strange.length)} things can happen. Each of them owes you something if you live.</p><div class="grid" style="grid-template-columns:1fr 1fr;gap:4mm 7mm">${W.strange.map(s => `<div><h3>${own(s.name)}</h3><p style="margin-top:.8mm">${own(s.what)}</p></div>`).join('')}</div>${shot('ui_strange', 'style="flex:1;min-height:0;margin-top:6mm"')}`, 'night');

// Doors, and the endless vigil.
section = 'Three Doors';
const usual = x => x === 1 ? 'as usual' : pct(x);
page(`<h2>Three doors</h2><p class="lead">Harder is always a choice, and always worth something.</p>${rows(W.doors)}${rows([...W.streak, ...W.wager])}
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:5mm;flex:1;min-height:0"><div class="box"><h3>What a streak is called</h3><table>${facts.streaks.map(s => `<tr><td>From ${s.from} on</td><td class="n">${nice(s.name)}</td></tr>`).join('')}</table><p class="small" style="margin-top:2mm">A wager can be ${facts.wagers.slice(0, -1).join(', ')} or ${facts.wagers.at(-1)} gold.</p></div><div style="min-height:0">${shot('ui_doors', 'style="height:100%"')}</div></div>`, '', 'doors');
flow('<h2>All of the doors</h2>', facts.doors.map(d => `<div class="it" style="display:block"><span class="side">${nice(d.worth)}</span><h3>${title(d.name)}</h3><p>${nice(d.about)}</p><p class="small dim">Harm ${usual(d.harm)}, life ${usual(d.life)}, how many ${usual(d.many)}. Pays ${pct(d.gold)} of the usual gold${d.find ? ', something good for each' : ''}${d.tonics ? ', a tonic for each' : ''}.</p>${d.asks ? `<p class="small red">${nice(d.asks)}.</p>` : ''}${d.friends ? '<p class="small green">Only where there is more than one of you.</p>' : ''}</div>`), { cols: 2, again: 'Doors', fill: 'ui_camp' });
chapter('The Endless Vigil', 'feat_Rain', 'A stair with no bottom. You go down it fighting, and it is not a matter of whether you fall. How deep can you get?', 'vigil');
page(`<h2>How it goes</h2>${rows(W.vigil)}`);
page(`<h2>${Many(facts.nights.length)} nights</h2><p class="lead">At the first stair the host chooses how hard. How deep you got is kept for each of them.</p>
<div class="wide"><table><tr><th>Night</th><th></th><th></th><th>Harm</th><th>Life</th><th>How many</th><th>Gold</th></tr>${facts.nights.map(n => `<tr><td><b>${title(n.name)}</b></td><td class="red">${nice(n.hard)}</td><td>${nice(n.about)}</td><td class="n">${pct(n.harm)}</td><td class="n">${pct(n.life)}</td><td class="n">${pct(n.many)}</td><td class="n">${pct(n.pay)}</td></tr>`).join('')}</table></div>${shot('ui_camp', 'style="flex:1;min-height:0;margin-top:7mm"')}<p class="cap">A camp. Everything is for sale, and nobody hits anybody.</p>`);
flow(`<h2>Goals and rewards</h2><p class="lead">${Many(facts.goals.length)} of them, each of it in one run. What is won is won for good, and most of it can be had no other way.</p>`, facts.goals.map(g => item(title(g.name), `<p>${nice(g.text)}</p>`)), { cols: 3, again: 'Goals', fill: 'ui_goals' });

// Meetings.
section = 'Somebody Asks';
flow(`<h2>Somebody asks</h2><p class="lead">There are ${facts.events.length} meetings on the stair. Every one of them asks for something. This is what each answer costs, and brings.</p>`, facts.events.map(e => `<div class="it" style="display:block"><h3>${title(e.name)}</h3><p class="tale small" style="margin:.6mm 0 1mm">${nice(e.scene)}</p><table>${e.picks.filter(p => p.gift !== 'nothing' || p.or || p.cost !== 'free').map(p => `<tr><td style="width:40%">${nice(p.name)}</td><td>${p.cost !== 'free' ? `<span class="red">${p.cost}.</span> ` : ''}${p.gift === 'nothing' ? 'Nothing' : cap(p.gift)}${p.or ? `, or ${p.or.gift}` : ''}</td></tr>`).join('')}</table></div>`), { cols: 2, id: 'choices', again: 'Somebody asks', fill: 'ui_asked' });
function cap(s) { return s.replace(/^./, c => c.toUpperCase()); }

// Town.
chapter('Lowmarch', 'town', 'It is a small town with a large well. Everyone in it is kind to you. Think about that later.', 'town');
page(`<h2>Who to see</h2><div id="town-list">${W.town.map(t => `<div class="friendrow"><div><h3>${own(t.who)}</h3><p class="small dim">${own(t.what)}</p></div><p>${own(t.good)}</p></div>`).join('')}</div>
<div style="margin-top:auto"><div class="box"><h3>For good</h3><table>${facts.favours.map(f => `<tr><td>${nice(f.does)}</td><td class="n">from ${f.first}</td><td class="n">×${f.most}</td></tr>`).join('')}</table></div></div>`);
flow('<h2>What is on the belt</h2>', facts.uses.map(u => item(title(u.name), `<p>${nice(u.does)}</p>`, { pic: u.picture, side: `${u.price} gold, carry ${u.most}` })), { cols: 2, fill: 'ui_shop' });
const goal = g => g.floor ? ` <span class="dim">(${g.floor > 600 ? 'side stair' : `floor ${g.floor}`})</span>` : '';
flow('<h2>Errands</h2><p class="lead">People have troubles, and they pay. The main road is told in the sealed pages; these are safe.</p>', facts.quests.filter(q => q.name !== 'THE SILENT STAIR' && q.name !== 'FOUR WENT DOWN').map(q => `<div class="it" style="display:block"><h3>${title(q.name)}</h3><p class="small dim">${title(q.giver)}${q.from ? `, from floor ${q.from}` : ''}</p><p style="margin-top:.6mm">${nice(q.ask)}</p><ol class="small" style="margin:1mm 0 0 4mm">${q.steps.map(s => `<li>${nice(s.ask)}${goal(s.goal)}</li>`).join('')}</ol>${q.pay.length ? `<p class="small green">Pays ${[...new Set(q.pay)].map(p => /[A-Z]{2}/.test(p) ? title(p) : p).join(', ')}.</p>` : ''}</div>`), { cols: 2, again: 'Errands', fill: 'town' });

// Friends and tips.
section = 'Together';
page(`${shot('ui_friends').replace('class="shot"', 'class="shot bleed" style="height:74mm"')}<h2>Together</h2><p class="lead">Two to four of you. It is not easier. It is a great deal better.</p>${rows(W.friends)}<div class="box" style="margin-top:auto"><p><b>Things to say</b> without a microphone: ${facts.says.map(nice).join(' &nbsp; ')}</p></div>`, '', 'friends');
section = 'Said at the Well';
flow('<h2>Said at the well</h2><p class="lead">Written down as it was told, by people still wringing out their coats.</p>', W.tips.map(t => `<div class="it"><p>${own(t)}</p></div>`), { cols: 2, id: 'tips', again: 'Said at the well', fill: 'ui_stairs' });

// Sealed.
section = 'The Sealed Pages';
page(`<h1>Stop here</h1>${W.stop.map(t => `<p class="lead" style="font-size:15pt">${own(t)}</p>`).join('')}`, 'seal', 'sealed');
page(`<h2>Where the secrets are</h2>${rows(W.hidden)}
<div class="grid" style="grid-template-columns:1fr 1fr;margin-top:6mm"><div class="box"><h3>Boxes held shut by hands</h3>${W.boxes.map(b => `<p style="margin-top:1mm"><b>${own(b.name)}.</b> ${own(b.what)}</p>`).join('')}</div><div>${shot('ui_box', 'style="height:100%"')}</div></div>`);
flow(`<h2>What the mouths want to hear</h2><p class="lead">${Many(facts.riddles.length)} riddles. A wrong answer bites for 22% of your life.</p>`, facts.riddles.map(r => `<div class="it"><div><p class="small">${nice(r.asks)}</p><h3 class="red">${title(r.answer)}</h3></div></div>`), { cols: 3, again: 'Riddles', fill: 'foe_Handful' });
flow(`<h2>${Many(facts.deeds.length)} deeds, and how</h2><p class="lead">Each gives a thing that can be had no other way.</p>`, facts.deeds.map((d, i) => { const n = by(facts.named, d.name); return item(title(d.name), `<p>${own(W.deeds[i])}</p>${perks(n.perks)}`, { pic: n.picture, side: title(n.what) }); }), { cols: 2, again: 'Deeds', fill: 'big_Redhand' });
for (const [n, w] of [['MIREMAW', 'floor 5, behind a wall'], ['THE STRAW KING', 'under the barn'], ['THE FIFTH DELVER', 'floor 18, behind a wall'], ['THE OTHER HESK', 'floor 18'], ['MAE, TONGUE-CUTTER', 'floor 24'], ['THE FIRST SLEEPER', 'floor 27']]) lordPage(by(facts.foes, n), w);
flow(`<h2>${Many(facts.books.length)} torn books</h2><p class="lead">Five leaves each, lying off the way. A whole one is a skill point. Together they say what was done.</p>`, facts.books.map(b => `<div class="it" style="display:block"><h3>${title(b.name)}</h3><p class="small dim">${title(b.by)}</p>${b.leaves.map(l => `<p style="margin-top:1mm">${nice(l)}</p>`).join('')}</div>`), { cols: 2, again: 'Torn books', fill: 'place_16' });
flow('<h2>What the stones say</h2>', inOrder.map(p => `<div class="it" style="display:block"><h3>${title(p.name)}</h3>${p.tablets.map(t => `<p style="margin-top:1mm">${nice(t)}</p>`).join('')}</div>`), { cols: 2, again: 'The stones', fill: 'place_19' });
const say = l => l.map(x => `<p>${nice(x)}</p>`).join('');
page(`<h2>What was done</h2><p class="lead">${own(W.done)}</p>
<div class="grid" style="grid-template-columns:1fr 1fr"><div><h3>The small room</h3><div class="ending" style="columns:1;margin-top:2mm">${say(facts.story.small_room)}</div></div><div><h3>Mae, at the top of the tower</h3><div class="ending" style="columns:1;margin-top:2mm">${say(facts.story.mae)}</div></div></div>
<div class="box" style="margin-top:auto"><p>${own(W.carried)}</p></div>`, 'night');
page(`<h2>Three endings</h2>${[['Ring it', facts.story.endings[0]], ['Cut the rope', facts.story.endings[1]], ['Hum the tune', facts.story.endings[2]]].map(([a, l]) => `<h3 class="red" style="margin:3mm 0 1.6mm;font-size:21pt">${a}</h3><div class="ending">${say(l)}</div>`).join('')}
<div class="box" style="margin-top:auto"><p>${own(W.third)}</p></div>`);
page(`<div style="margin:auto 0"><h1 style="font-size:80pt">Go to sleep</h1><p class="lead" style="margin-top:6mm">She says it’s your night off.</p></div>`, 'night');

// ---- put together -----------------------------------------------------------------------

saveSheet();
const body = `<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Lowmarch almanac</title><meta name="claude:search" content="The printed-style strategy guide to the game HUSH: controls, marks, callings, builds, skills, weapons, armour suits, named things, spells, charms, foes and guardians with their blows, events, town, errands, co-op, tips, and sealed pages of secrets and endings."><meta name="viewport" content="width=device-width, initial-scale=1"><link rel="stylesheet" href="guide.css"></head><body>${pages.join('\n')}</body></html>`;
copyFileSync(new URL('./guide.css', import.meta.url), `${out}/guide.css`);
writeFileSync(`${out}/index.html`, body);

const { chromium } = createRequire(import.meta.url)('playwright');
const browser = await chromium.launch();
const tab = await browser.newPage({ viewport: { width: 1000, height: 1300 } });
await tab.goto(`file://${out}/index.html`);
const count = await tab.evaluate(async () => {
  await document.fonts.ready;
  await Promise.all([...document.images].map(i => i.decode().catch(() => {})));
  // Pour what is too much for a page onto the next.
  const full = c => c.scrollWidth > c.clientWidth + 2 || c.scrollHeight > c.clientHeight + 2;
  for (const first of [...document.querySelectorAll('.flow')]) {
    let now = first, cols = first.querySelector('.cols');
    const items = [...cols.children];
    items.forEach(i => i.remove());
    for (const it of items) {
      cols.append(it);
      if (!full(cols) || cols.children.length === 1) continue;
      it.remove();
      const next = now.cloneNode(false);
      next.removeAttribute('id');
      next.innerHTML = `<div class="head again"><h2>${first.dataset.again}</h2></div>`;
      const more = cols.cloneNode(false);
      next.append(more);
      now.after(next);
      (now = next), (cols = more);
      cols.append(it);
    }
    cols.style.columnFill = 'balance';
    if (full(cols)) cols.style.columnFill = '';
    // A last page with little on it has room for a picture.
    const used = Math.max(...[...cols.children].map(c => c.getBoundingClientRect().bottom)) - cols.getBoundingClientRect().top;
    if (first.dataset.fill && cols.clientHeight - used > 240) {
      cols.classList.add('done');
      cols.style.height = `${used + 2}px`;
      cols.insertAdjacentHTML('afterend', `<img class="shot fill" alt="" src="${first.dataset.fill}">`);
    }
  }
  const all = [...document.querySelectorAll('.page')];
  all.forEach((p, i) => { if (i && !p.matches('.seal')) p.insertAdjacentHTML('beforeend', `<div class="foot"><b>${i + 1}</b><span>${p.dataset.sec}</span></div>`); });
  for (const n of document.querySelectorAll('[data-page]')) n.textContent = all.indexOf(document.getElementById(n.dataset.page)) + 1;
  // What does not fit is a mistake; say so.
  return { pages: all.length, over: all.map((p, i) => [i + 1, p.scrollHeight - p.clientHeight, p.dataset.sec]).filter(x => x[1] > 3) };
});
writeFileSync(`${out}/index.html`, '<!DOCTYPE html>\n' + await tab.evaluate(() => document.documentElement.outerHTML));
await tab.pdf({ path: `${out}/HUSH-guide.pdf`, preferCSSPageSize: true, printBackground: true });
await browser.close();
console.log(count.pages, 'pages;', sheet.length, 'icons; too full:', JSON.stringify(count.over), 'without a picture:', missing.join(' '));
