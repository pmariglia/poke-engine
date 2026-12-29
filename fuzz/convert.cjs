const { Dex } = require('./showdown.cjs');

class Skip extends Error {}
const skip = reason => {
	throw new Skip(reason);
};

const upper = x => (Dex.toID(x) || 'none').toUpperCase();

const WEATHER = {
	raindance: 'RAIN',
	sunnyday: 'SUN',
	sandstorm: 'SAND',
	hail: 'HAIL',
	snowscape: 'SNOW',
	snow: 'SNOW',
	desolateland: 'HARSHSUN',
	primordialsea: 'HEAVYRAIN',
	deltastream: 'DELTASTREAM',
};

const STATUS = { '': 'NONE', brn: 'BURN', slp: 'SLEEP', frz: 'FREEZE', par: 'PARALYZE', psn: 'POISON', tox: 'TOXIC', fnt: 'NONE' };

const VOLATILES = new Set([
	'aquaring', 'attract', 'autotomize', 'bounce', 'charge', 'confusion', 'curse', 'defensecurl', 'destinybond', 'dig',
	'disable', 'dive', 'electroshot', 'embargo', 'encore', 'flashfire', 'fly', 'focusenergy', 'foresight', 'freezeshock',
	'gastroacid', 'geomancy', 'glaiverush', 'grudge', 'healblock', 'iceburn', 'imprison', 'ingrain', 'laserfocus',
	'leechseed', 'lockedmove', 'magnetrise', 'meteorbeam', 'minimize', 'miracleeye', 'mustrecharge', 'nightmare',
	'noretreat', 'octolock', 'partiallytrapped', 'phantomforce', 'powertrick', 'rage', 'razorwind', 'roost', 'saltcure',
	'shadowforce', 'skullbash', 'skyattack', 'slowstart', 'smackdown', 'solarbeam', 'solarblade', 'sparklingaria',
	'stockpile', 'substitute', 'syrupbomb', 'tarshot', 'taunt', 'telekinesis', 'throatchop', 'torment', 'trapped',
	'truant', 'unburden', 'uproar', 'yawn',
]);

const DERIVED = new Set(['stall', 'chillyreception', 'choicelock', 'trapper', 'twoturnmove', 'perishsong', 'protosynthesis', 'quarkdrive']);

const types = list => [upper(list[0]), list[1] ? upper(list[1]) : 'TYPELESS'];

function lockedMove(pokemon) {
	if (pokemon.volatiles.lockedmove) return pokemon.volatiles.lockedmove.move;
	if (pokemon.volatiles.choicelock && pokemon.getItem().isChoice && !pokemon.ignoringItem()) {
		return pokemon.volatiles.choicelock.move;
	}
	if (pokemon.ability === 'gorillatactics' && !pokemon.ignoringAbility()) return pokemon.abilityState.choiceLock || null;
	return null;
}

function convertPokemon(pokemon) {
	const stats = pokemon.storedStats;
	const evs = pokemon.set.evs || {};
	const sleeping = pokemon.status === 'slp';
	const resting = sleeping && pokemon.statusState.source === pokemon;
	const elapsed = sleeping ? (resting ? 3 : pokemon.statusState.startTime) - pokemon.statusState.time : 0;
	const turnsAsleep = Math.ceil(elapsed / (pokemon.ability === 'earlybird' ? 2 : 1));
	const lock = lockedMove(pokemon);
	const moves = [0, 1, 2, 3].map(i => {
		const slot = pokemon.moveSlots[i];
		if (!slot) return 'NONE;false;0';
		return `${upper(slot.id)};${!!lock && lock !== slot.id};${Math.min(slot.pp, 100)}`;
	});
	return [
		upper(pokemon.species.id).replace(/^MINIOR(?!METEOR).*/, 'MINIOR'),
		pokemon.level,
		...types(pokemon.types),
		...types(pokemon.species.types),
		pokemon.hp,
		pokemon.maxhp,
		upper(pokemon.ability),
		upper(pokemon.baseAbility),
		upper(pokemon.item),
		upper(pokemon.set.nature || 'serious'),
		['hp', 'atk', 'def', 'spa', 'spd', 'spe'].map(s => evs[s] ?? 0).join(';'),
		stats.atk, stats.def, stats.spa, stats.spd, stats.spe,
		STATUS[pokemon.status],
		resting ? 3 - turnsAsleep : 0,
		sleeping && !resting ? turnsAsleep : 0,
		pokemon.weighthg / 10,
		...moves,
		false,
		!!pokemon.terastallized,
		upper(pokemon.teraType),
		!!(pokemon.shieldBoost || pokemon.swordBoost || pokemon.bondTriggered),
	].join(',');
}

function convertSide(battle, side, order) {
	const active = side.active[0];
	const volatiles = active.volatiles;
	const conditions = side.sideConditions;
	const duration = id => conditions[id]?.duration || 0;
	const layers = id => conditions[id]?.layers || (conditions[id] ? 1 : 0);

	if (active.transformed) skip('transform');
	if (active.addedType) skip('added type');
	if (side.slotConditions[0].revivalblessing) skip('revival blessing');

	const switchingAlive = s => battle.requestState === 'switch' && !!s.active[0].switchFlag && s.active[0].hp > 0;
	const queued = battle.queue.list.find(a => a.choice === 'move' && a.pokemon === active);
	const willRecharge = switchingAlive(side.foe) && queued?.move.id === 'recharge';

	const names = [];
	for (const id in volatiles) {
		if (id === 'mustrecharge' && willRecharge) continue;
		if (id === 'trapped' && volatiles.noretreat) continue;
		if (id === 'truant' && volatiles.mustrecharge) continue;
		if (id === 'partiallytrapped' && side.foe.active[0] !== volatiles.partiallytrapped.source) continue;
		if (VOLATILES.has(id)) names.push(id.toUpperCase());
		else if (!DERIVED.has(id)) skip(`volatile ${id}`);
	}
	for (const id of ['protosynthesis', 'quarkdrive']) {
		if (volatiles[id]) names.push((id + volatiles[id].bestStat).toUpperCase());
	}
	if (volatiles.perishsong) names.push(`PERISH${volatiles.perishsong.duration}`);
	if (active.hp && active.types.join() !== active.species.types.join()) names.push('TYPECHANGE');

	const slowStart = active.ability === 'slowstart' && active.abilityState.counter || 0;
	if (slowStart) names.push('SLOWSTART');

	const elapsed = id => (volatiles[id] ? 3 - volatiles[id].duration : 0);
	const lock = volatiles.lockedmove;
	const durations = [
		volatiles.confusion ? volatiles.confusion.initialTime - volatiles.confusion.time : 0,
		elapsed('encore'),
		lock ? (lock.trueDuration <= 1 ? 2 : 0) : 0,
		slowStart,
		elapsed('taunt'),
		volatiles.yawn ? 2 - volatiles.yawn.duration : 0,
		volatiles.healblock?.duration || 0,
		volatiles.throatchop?.duration || 0,
		volatiles.partiallytrapped?.duration || 0,
	];

	const residualsDone = battle.requestState === 'switch' && !battle.queue.list.some(a => a.choice === 'residual');
	const turn = battle.turn + (residualsDone ? 1 : 0);
	const wish = side.slotConditions[0].wish;
	const future = side.foe.slotConditions[0].futuremove;

	const forceSwitch = switchingAlive(side);
	if (forceSwitch && residualsDone) skip('switch forced after residuals');
	const saved = switchingAlive(side.foe) && queued && !willRecharge && active.hp > 0 ? upper(queued.move.id) : 'NONE';

	const lastId = volatiles.encore ? volatiles.encore.move : active.lastMove?.id;
	const lastIndex = active.moveSlots.findIndex(m => m.id === lastId);
	const lastUsed = active.activeMoveActions === 0 ?
		`switch:${order.indexOf(active)}` : lastIndex >= 0 ? `move:${lastIndex}` : 'move:none';

	const boosts = active.boosts;
	const serialized = [
		...[0, 1, 2, 3, 4, 5].map(i => convertPokemon(order[i])),
		order.indexOf(active),
		[
			duration('auroraveil'), 0, side.slotConditions[0].healingwish ? 1 : 0, duration('lightscreen'), 0,
			side.slotConditions[0].lunardance ? 1 : 0, 0, duration('mist'),
			volatiles.stall ? Math.round(Math.log(volatiles.stall.counter) / Math.log(3)) : 0,
			0, duration('reflect'), duration('safeguard'), layers('spikes'), layers('stealthrock'), layers('stickyweb'),
			duration('tailwind'), active.status === 'tox' ? active.statusState.stage || 0 : 0, layers('toxicspikes'), 0,
		].join(';'),
		names.join(':'),
		durations.join(';'),
		volatiles.substitute?.hp || 0,
		boosts.atk, boosts.def, boosts.spa, boosts.spd, boosts.spe, boosts.accuracy, boosts.evasion,
		wish ? wish.startingTurn + 3 - turn : 0,
		wish ? Math.floor(wish.hp) : 0,
		future ? future.endingTurn + 2 - turn : 0,
		future ? order.indexOf(future.source) : 0,
		forceSwitch,
		saved,
		active.switchFlag === 'batonpass',
		active.switchFlag === 'shedtail',
		false,
		lastUsed,
		false,
	].join('=');
	return { serialized, saved, active };
}

function convert(battle, orders) {
	const field = battle.field;
	for (const id in field.pseudoWeather) {
		if (id !== 'trickroom' && !id.endsWith('mod')) skip(`pseudo weather ${id}`);
	}
	const sides = battle.sides.map((s, i) => convertSide(battle, s, orders[i]));
	const trickRoom = field.pseudoWeather.trickroom;
	return {
		sides,
		serialized: [
			sides[0].serialized,
			sides[1].serialized,
			field.weather ? `${WEATHER[field.weather]};${field.weatherState.duration || -1}` : 'NONE;-1',
			field.terrain ? `${field.terrain.toUpperCase()};${field.terrainState.duration}` : 'NONE;0',
			`${!!trickRoom};${trickRoom?.duration || 0}`,
			false,
		].join('/'),
	};
}

module.exports = { convert, Skip, upper };
