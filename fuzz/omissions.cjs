const logged = text => ({ log }) => log.some(line => line.includes(text));
const active = test => context => context.battle.sides.some(side => side.active[0] && test(side.active[0])) || context.active.some(test);
const only = pattern => ({ details }) => details.length > 0 && details.every(d => pattern.test(d));

module.exports = [
	{ id: 'harvest', why: 'the last eaten berry is not tracked', test: logged('ability: Harvest') },
	{ id: 'cud chew', why: 'the last eaten berry is not tracked', test: logged('ability: Cud Chew') },
	{ id: 'disable', why: 'Disable has no duration or disabled move', test: c => logged('|Disable')(c) || active(p => p.volatiles.disable)(c) },
	{
		id: 'shed skin',
		why: 'Shed Skin always cures',
		test: c => c.battle.sides.some(s => s.active[0].ability === 'shedskin' && s.active[0].status) && c.details.some(d => /active status/.test(d)),
	},
	{ id: 'rage fist', why: 'the number of times hit is not tracked', test: only(/damage RAGEFIST/) },
	{ id: 'stomping tantrum', why: 'a failed previous move is not tracked', test: only(/damage (STOMPINGTANTRUM|TEMPERFLARE)/) },
	{ id: 'beat up', why: 'the base attack of each party member is not in the state', test: only(/damage BEATUP/) },
	{ id: 'triple axel into stamina', why: 'one damage value is calculated for all hits', test: c => c.log.some(l => l.includes('|Stamina|')) && only(/damage TRIPLEAXEL/)(c) },
	{ id: 'eviolite', why: 'the engine does not know which Pokemon can evolve', test: c => c.active.some(p => p.item === 'eviolite' && !p.baseSpecies.nfe) && only(/damage/)(c) },
	{ id: 'raised evasion', why: 'moves that never miss are stored as 100% accurate', test: c => logged('|-miss|')(c) && active(p => p.boosts.evasion > 0)(c) },
	{ id: 'terapagos', why: 'needs an instruction that changes max HP, and the Stellar type', test: active(p => p.species.baseSpecies === 'Terapagos') },
	{ id: 'disguise on a miss', why: 'formes change before the accuracy check', test: c => logged('|-miss|')(c) && active(p => ['disguise', 'iceface'].includes(p.ability))(c) },
];
