const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const readline = require('node:readline');
const { parseArgs } = require('node:util');
const { Battle, PRNG, Teams, startRecording, commitChoices } = require('./showdown.cjs');
const { convert, Skip, upper } = require('./convert.cjs');
const omissions = require('./omissions.cjs');

const { values: args } = parseArgs({
	options: {
		seed: { type: 'string', default: '1' },
		start: { type: 'string', default: '0' },
		games: { type: 'string', default: '100' },
		shard: { type: 'string', default: '0/1' },
		step: { type: 'string' },
		format: { type: 'string', default: 'gen9ou' },
		teams: { type: 'string' },
		keep: { type: 'boolean', default: false },
		quiet: { type: 'boolean', default: false },
		corrupt: { type: 'boolean', default: false },
		checker: { type: 'string', default: path.join(__dirname, '..', 'target', 'fuzz', 'release', 'fuzz-checker') },
	},
});

const checker = spawn(args.checker, [], { stdio: ['pipe', 'pipe', 'inherit'] });
const lines = readline.createInterface({ input: checker.stdout })[Symbol.asyncIterator]();
async function check(fields) {
	checker.stdin.write(fields.join('\t') + '\n');
	const { value, done } = await lines.next();
	if (done) throw new Error('fuzz-checker exited');
	return value.split('\t');
}

const pick = (rng, list) => list[rng.random(list.length)];

const teams = args.teams && fs.readdirSync(args.teams).sort()
	.map(file => Teams.import(fs.readFileSync(path.join(args.teams, file), 'utf8')));

function startBattle(game) {
	const battle = new Battle({ formatid: teams ? args.format : 'gen9randombattle', seed: `${args.seed},${game},7,9` });
	const rng = new PRNG(`${game},${args.seed},5,6`);
	for (const [i, id] of ['p1', 'p2'].entries()) {
		const team = teams && { team: structuredClone(pick(rng, teams)) };
		battle.setPlayer(id, { name: id, seed: `${args.seed},${game},${i + 1},11`, ...team });
	}
	if (battle.requestState === 'teampreview') {
		for (const side of battle.sides) {
			if (!side.choose(`team ${1 + rng.random(side.pokemon.length)}`)) throw new Error(side.choice.error);
		}
		commitChoices(battle);
	}
	return battle;
}

function choose(side, order, rng) {
	const request = side.activeRequest;
	if (!request || request.wait) return { command: '', encoded: 'n' };
	const active = side.active[0];
	const switches = side.pokemon
		.map((p, i) => ({ command: `switch ${i + 1}`, encoded: `s${order.indexOf(p)}`, usable: i > 0 && !p.fainted }))
		.filter(s => s.usable);
	if (request.forceSwitch) {
		if (side.slotConditions[0].revivalblessing) return { command: 'default', encoded: null };
		return switches.length ? pick(rng, switches) : { command: 'pass', encoded: 'n' };
	}
	const moves = [];
	request.active[0].moves.forEach((m, i) => {
		if (m.disabled || m.pp === 0) return;
		const slot = active.moveSlots.findIndex(s => s.id === m.id);
		const encoded = m.id === 'recharge' ? 'n' : slot < 0 ? null : `m${slot}`;
		moves.push({ command: `move ${i + 1}`, encoded });
		if (request.active[0].canTerastallize && rng.random(6) === 0) {
			moves.push({ command: `move ${i + 1} terastallize`, encoded: encoded && encoded.replace('m', 't') });
		}
	});
	const canSwitch = !request.active[0].trapped && !request.active[0].maybeTrapped && switches.length;
	return canSwitch && rng.random(5) === 0 ? pick(rng, switches) : pick(rng, moves);
}

const encodeOracle = side => [
	side.hits.filter(h => h.move !== 'futuresight').map(h => `${upper(h.move)}:${h.damage}:${h.crit}:${h.roll}`).join(','),
	side.confusion ?? '',
	side.hits.find(h => h.move === 'futuresight')?.damage ?? '',
].join('|');

function attempt(f) {
	try {
		return { value: f() };
	} catch (e) {
		if (!(e instanceof Skip)) throw e;
		return { reason: e.message };
	}
}

const stats = { games: 0, steps: 0, matched: 0, skipped: {}, omitted: {} };
const count = (bucket, key) => {
	bucket[key] = (bucket[key] || 0) + 1;
};

async function play(game) {
	const rng = new PRNG(`${game},${args.seed},3,4`);
	const battle = startBattle(game);
	const orders = battle.sides.map(s => s.pokemon.slice());
	for (let step = 0; !battle.ended; step++) {
		if (step > 2000) throw new Error(`game ${game} does not end`);
		const pre = attempt(() => convert(battle, orders));
		const speeds = battle.sides.map(s => (s.active[0].hp > 0 ? s.active[0].getStat('spe', false, false) : '')).join();
		const choices = battle.sides.map((s, i) => choose(s, orders[i], rng));
		if (pre.value) {
			choices.forEach((c, i) => {
				const { saved, active } = pre.value.sides[i];
				if (c.command === '' && saved !== 'NONE') {
					const slot = active.moveSlots.findIndex(m => upper(m.id) === saved);
					c.encoded = slot < 0 ? null : `m${slot}`;
				}
			});
		}
		const items = new Map(battle.sides.flatMap(s => s.pokemon).map(p => [p, p.item]));
		const logStart = battle.log.length;
		const recording = startRecording();
		battle.sides.forEach((s, i) => {
			if (choices[i].command && !s.choose(choices[i].command)) {
				throw new Error(`game ${game} step ${step}: ${choices[i].command} rejected: ${s.choice.error}`);
			}
		});
		commitChoices(battle);
		if (battle.ended) break;
		stats.steps++;
		const post = attempt(() => convert(battle, orders));
		const unencodable = choices.find(c => c.encoded === null);
		const transformed = battle.log.slice(logStart).some(l => l.startsWith('|-transform|')) && 'transform';
		const reason = pre.reason || post.reason || transformed || (unencodable && 'choice outside the move set');
		if (reason) {
			count(stats.skipped, reason);
			continue;
		}
		let expected = post.value.serialized;
		if (args.corrupt) expected = corrupt(expected, rng);
		const fields = [
			pre.value.serialized, choices[0].encoded, choices[1].encoded,
			encodeOracle(recording.sides[0]), encodeOracle(recording.sides[1]), expected, speeds,
		];
		const [verdict, ...details] = await check(fields);
		const log = battle.log.slice(logStart).filter((l, i, all) => l && !/^\|(t:|upkeep|split|$)/.test(l) && !(all[i - 2] || '').startsWith('|split'));
		const describe = () => [
			`${args.seed}:${game}:${step} turn ${battle.turn} ${verdict}`,
			`choices: ${choices.map(c => `${c.command || 'wait'} (${c.encoded})`).join(' / ')}`,
			...details, 'log:', ...log.map(l => `  ${l}`),
			...battle.sides.map((s, i) => `${s.id} ${pre.value.sides[i].active.species.id} -> ${s.active[0].species.id} ability=${s.active[0].ability} item=${s.active[0].item} last=${s.active[0].lastItem}`),
		].join('\n');
		if (args.step === String(step)) {
			console.log(describe());
			console.log(`pre: ${fields[0]}\npost: ${expected}\noracle: ${fields[3]} / ${fields[4]}`);
			return true;
		}
		if (verdict === 'match') {
			stats.matched++;
			continue;
		}
		if (verdict.startsWith('unknown') || verdict.startsWith('unparseable')) {
			count(stats.skipped, verdict);
			continue;
		}
		const omission = omissions.find(o => o.test({ verdict, details, log, battle, active: pre.value.sides.map(s => s.active), items, choices }));
		if (omission) {
			count(stats.omitted, omission.id);
			continue;
		}
		if (args.step === undefined) console.log(describe() + '\n');
		if (!args.keep) return false;
		count(stats, 'divergences');
	}
	return true;
}

const HP_FIELD = 6;
function corrupt(serialized, rng) {
	const parts = serialized.split('/');
	const side = parts[0].split('=');
	const slot = rng.random(6);
	const pokemon = side[slot].split(',');
	if (Number(pokemon[HP_FIELD]) > 1) pokemon[HP_FIELD] = Number(pokemon[HP_FIELD]) - 1;
	else pokemon[HP_FIELD] = 2;
	side[slot] = pokemon.join(',');
	parts[0] = side.join('=');
	return parts.join('/');
}

(async () => {
	const [shard, shards] = args.shard.split('/').map(Number);
	const start = Number(args.start);
	const end = args.step === undefined ? start + Number(args.games) : start + 1;
	let failed = false;
	for (let game = start; game < end; game++) {
		if (game % shards !== shard) continue;
		if (!await play(game)) {
			console.log(`clean games before divergence: ${stats.games}`);
			failed = true;
			break;
		}
		stats.games++;
	}
	if (args.step === undefined) console.log(JSON.stringify(stats));
	checker.stdin.end();
	process.exitCode = failed ? 1 : 0;
})();
