#!/usr/bin/env node
/* Checks the "Controls" screens of src/keys.js (msx-core 5.1): the d-pad reaches every key from every key, each key
   shows up once, the whole MSX matrix is there, the grid opens on the key in use, and the presses each change takes.
   Usage: node tools/check-keys.js */
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
global.window = global;
for (const f of ['i18n.js', 'keys.js']) vm.runInThisContext(fs.readFileSync(path.join(__dirname, '..', 'src', f), 'utf8'));
const K = Lume.keys;
let bad = 0;
const check = (ok, text) => { if (!ok) { bad++; console.log('FAIL ' + text); } };

/* the 88 keys of the MSX matrix, rows 0 to 10 */
const MATRIX = ('0 1 2 3 4 5 6 7|8 9 - = \\ [ ] ;|\' ` , . / acc a b|c d e f g h i j|k l m n o p q r|s t u v w x y z|' +
  'shift ctrl graph caps code f1 f2 f3|f4 f5 esc tab stop bs select enter|space home ins del left up down right|' +
  'num* num+ num/ num0 num1 num2 num3 num4|num5 num6 num7 num8 num9 num- num, num.').split('|').flatMap(r => r.split(' '));
const WANT = { msx: [...MATRIX, 'btn1', 'btn2', 'both', 'none'], colecovision: [...'0123456789*#', 'btn1', 'btn2', 'btn3', 'btn4', 'none'] };
WANT.msx2 = WANT.msx;
check(MATRIX.length === 88 && new Set(MATRIX).size === 88, 'the matrix has 88 keys');

/* presses from one key to each other key, breadth first over the real moves (the remembered column is part of the state) */
function distances(rows, from) {
  const id = p => p.r + ',' + p.i + ',' + p.x, start = K.find(rows, from), seen = new Set([id(start)]), dist = { [from]: 0 };
  let edge = [start];
  for (let n = 1; edge.length; n++) {
    const next = [];
    for (const p of edge) for (const d of 'UDLR') {
      const q = K.step(rows, p, d);
      if (seen.has(id(q))) continue;
      seen.add(id(q)); next.push(q);
      const c = rows[q.r][q.i][0];
      if (!(c in dist)) dist[c] = n;
    }
    edge = next;
  }
  return dist;
}

for (const sys of Object.keys(K.SYSTEMS)) {
  const { rows, buttons } = K.SYSTEMS[sys], keys = rows.flat().filter(K.isKey).map(it => it[0]), want = WANT[sys];
  check(keys.length === new Set(keys).size, `${sys}: a key shows up twice`);
  check([...want].sort().join(' ') === [...keys].sort().join(' '), `${sys}: missing [${want.filter(c => !keys.includes(c))}] unexpected [${keys.filter(c => !want.includes(c))}]`);
  const width = r => r.reduce((s, it) => s + it[1], 0);
  check(rows.every(r => width(r) === width(rows[0])), `${sys}: the rows have different widths`);
  let worst = 0;
  for (const from of keys) {
    const d = distances(rows, from), lost = keys.filter(c => !(c in d));
    check(!lost.length, `${sys}: from ${from} the d-pad does not reach ${lost}`);
    worst = Math.max(worst, ...Object.values(d));
  }
  for (const lang of Object.keys(Lume.i18n.dict)) {
    const names = keys.map(c => K.name(k => Lume.i18n.t(lang, k), c));
    check(new Set(names).size === names.length, `${sys} ${lang}: two keys with the same name`);
  }
  let sum = 0, n = 0, max = 0;
  buttons.forEach(([b, def], i) => {
    const s = { sys, changes: {}, i };
    check(K.press(s, 'keys', 'A') === 'keys-pick' && rows[s.pos.r][s.pos.i][0] === def, `${sys}: ${b} does not open on its key`);
    for (const [c, v] of Object.entries(distances(rows, def))) if (c !== def) { sum += v; n++; max = Math.max(max, v); }
  });
  console.log(`${sys}: ${keys.length} choices, ${buttons.length} buttons; d-pad presses in the grid: ${(sum / n).toFixed(1)} on average from the default key, ${max} at most (${worst} between any two)`);
}

/* the rules of the changes */
const s = { sys: 'msx', changes: { x: 'graph', l1: 'esc' }, i: 2 };
K.press(s, 'keys', 'X');
check(!('x' in s.changes) && s.changes.l1 === 'esc', 'X on a changed row gives back only its default');
K.press(s, 'keys', 'A'); K.press(s, 'keys-pick', 'L'); K.press(s, 'keys-pick', 'R');
check(K.press(s, 'keys-pick', 'A') === 'keys' && !('x' in s.changes), 'choosing the default key is not a change');
s.i = 11;
check(K.press(s, 'keys', 'A') === 'keys-confirm' && s.yes === false, 'the confirmation opens on No');
check(K.press(s, 'keys-confirm', 'A') === 'keys' && 'l1' in s.changes, 'No keeps the changes');
K.press(s, 'keys', 'A'); K.press(s, 'keys-confirm', 'U');
check(K.press(s, 'keys-confirm', 'A') === 'keys' && !Object.keys(s.changes).length, 'Yes undoes every change');
s.i = 11;
check(K.press(s, 'keys', 'A') === 'keys', 'with no change there is nothing to confirm');

console.log(bad ? 'FAILED' : 'ok');
process.exit(bad ? 1 : 0);
