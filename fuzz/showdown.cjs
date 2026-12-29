const path = require('node:path');

const root = process.env.SHOWDOWN_PATH || path.join(__dirname, '..', '..', 'pokemon-showdown');
const sim = require(path.join(root, 'dist', 'sim'));
const { BattleActions } = require(path.join(root, 'dist', 'sim', 'battle-actions'));

let recorder = null;

function record(name, wrap) {
	const original = BattleActions.prototype[name];
	BattleActions.prototype[name] = wrap(original);
}

record('getDamage', original => function (source, target, move, suppress) {
	if (!recorder) return original.call(this, source, target, move, suppress);
	recorder.roll = 0;
	const result = original.call(this, source, target, move, suppress);
	if (typeof result === 'number' && source?.side && move?.id) {
		recorder.sides[source.side.n].hits.push({
			move: move.id,
			damage: result,
			crit: target.getMoveHitData(move).crit ? 1 : 0,
			roll: recorder.roll,
		});
	}
	return result;
});

record('getConfusionDamage', original => function (pokemon, basePower) {
	const result = original.call(this, pokemon, basePower);
	if (recorder) recorder.sides[pokemon.side.n].confusion = result;
	return result;
});

sim.Battle.prototype.randomizer = function (baseDamage) {
	const tr = this.trunc;
	const roll = this.random(16);
	if (recorder) recorder.roll = roll;
	return tr(tr(baseDamage * (100 - roll)) / 100);
};

const addVolatile = sim.Pokemon.prototype.addVolatile;
sim.Pokemon.prototype.addVolatile = function (status, ...args) {
	const wasConfused = !!this.volatiles.confusion;
	const result = addVolatile.call(this, status, ...args);
	if (!wasConfused && this.volatiles.confusion) this.volatiles.confusion.initialTime = this.volatiles.confusion.time;
	return result;
};

function startRecording() {
	recorder = { roll: 0, sides: [0, 1].map(() => ({ hits: [], confusion: null })) };
	return recorder;
}

function commitChoices(battle) {
	const log = console.log;
	console.log = () => {};
	try {
		battle.commitChoices();
	} finally {
		console.log = log;
	}
}

module.exports = { ...sim, Battle: sim.Battle, Dex: sim.Dex, PRNG: sim.PRNG, startRecording, commitChoices, root };
