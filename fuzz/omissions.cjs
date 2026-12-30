const logged = text => ({ log }) => log.some(line => line.includes(text));
const active = test => context => context.battle.sides.some(side => side.active[0] && test(side.active[0])) || context.active.some(test);
const only = pattern => ({ details }) => details.length > 0 && details.every(d => pattern.test(d));
const onlyState = pattern => ({ details }) => {
	const fields = details.filter(d => /^(s[12] |weather|terrain|trick)/.test(d));
	return fields.length > 0 && fields.every(d => pattern.test(d));
};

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
	{ id: 'stomping tantrum', why: 'a failed previous move or a stat drop this turn is not tracked', test: only(/damage (STOMPINGTANTRUM|TEMPERFLARE|LASHOUT)/) },
	{ id: 'beat up', why: 'the base attack of each party member is not in the state', test: only(/damage BEATUP/) },
	{ id: 'triple axel into stamina, weak armor, multiscale or beak blast', why: 'one damage value is calculated for all hits', test: c => (c.log.some(l => /\|(Stamina|Weak Armor)\||ability: Flame Body/.test(l)) || (logged('move: Beak Blast')(c) && logged('|brn')(c)) || active(p => ['multiscale', 'shadowshield'].includes(p.ability))(c)) && only(/damage TRIPLEAXEL/)(c) },
	{ id: 'fluffy at low damage', why: 'modifiers of the final damage are applied to the base power', test: c => only(/damage/)(c) && active(p => p.ability === 'fluffy')(c) && c.details.every(d => { const [, ps, pe] = d.match(/ps=([\d.]+) pe=([\d.]+)/); return Math.abs(pe / ps - 1) < 0.1; }) },
	{ id: 'tinted lens at low damage', why: 'modifiers of the final damage are applied to the base power', test: c => only(/damage/)(c) && logged('|-resisted|')(c) && c.details.every(d => { const [, side, ps, pe] = d.match(/^s(\d) damage .*ps=([\d.]+) pe=([\d.]+)/) || []; return side && c.battle.sides[side - 1].active[0].ability === 'tintedlens' && ps - pe > 0 && pe / ps > 0.9; }) },
	{ id: 'stellar type', why: 'the types that already used their Stellar boost are not tracked', test: c => active(p => p.teraType === 'Stellar' && (p.terastallized || (p.fainted && !p.canTerastallize)))(c) && only(/damage/)(c) },
	{ id: 'libero or protean after soak', why: 'both use the same marker for a changed type', test: c => c.log.some(l => /typechange\|.*ability: (Libero|Protean)/.test(l)) && onlyState(/ active types: .* pe=\(WATER, TYPELESS\)/)(c) },
	{ id: 'eviolite', why: 'the engine does not know which Pokemon can evolve', test: c => active(p => !p.baseSpecies.nfe && ([p.item, c.items.get(p)].includes('eviolite') || c.log.includes(`|-item|${p.side.id}a: ${p.name}|Eviolite|[from] move: Trick`)))(c) && only(/damage/)(c) },
	{ id: 'supreme overlord after a revival', why: 'a revived Pokemon no longer counts as fainted', test: c => c.battle.sides.some(s => s.active[0].ability === 'supremeoverlord' && s.totalFainted > s.pokemon.filter(p => p.fainted).length) && only(/damage/)(c) },
	{ id: 'power herb without a target', why: 'a move without a target ends before its charge turn', test: c => logged('|Power Herb')(c) && logged('[notarget]')(c) },
	{ id: 'raised evasion', why: 'moves that never miss are stored as 100% accurate', test: c => logged('|-miss|')(c) && active(p => p.boosts.evasion > 0)(c) },
	{ id: 'magnet rise', why: 'Magnet Rise has no duration', test: logged('|Magnet Rise') },
	{ id: 'outrage and lum berry', why: 'the confusion from Outrage starts at the end of the turn', test: c => logged('[fatigue]')(c) && (logged('|Lum Berry|')(c) || logged('[from] move: Trick')(c) || !logged('|turn|')(c)) },
	{ id: 'outrage lock in the middle of a turn', why: 'the lock ends at the end of the turn', test: c => logged('[from] lockedmove')(c) && !logged('|turn|')(c) && onlyState(/ (volatiles: ps=(?!.*LOCKEDMOVE.* pe=).* pe=.*LOCKEDMOVE|active move\d disabled: ps=false pe=true)/)(c) },
	{ id: 'interrupted outrage in the middle of a turn', why: 'the engine ends an interrupted lock right away', test: c => (logged('|[from] confusion')(c) || logged('|cant|')(c)) && !logged('|turn|')(c) && onlyState(/ (volatiles: ps=.*LOCKEDMOVE.* pe=(?!.*LOCKEDMOVE)|active move\d disabled: ps=true pe=false)/)(c) },
	{ id: 'protect counter in the middle of a turn', why: 'the counter is reset at the end of the turn', test: c => onlyState(/ protect:/)(c) && !logged('|turn|')(c) },
	{ id: 'encore after a turn without moving', why: 'the chosen move is recorded even if its user could not move', test: c => c.log.some(l => l.startsWith('|cant|')) && (logged('|Encore||[still]')(c) || logged('|Encore|')(c) && onlyState(/ (encore turns:|volatiles: ps=.*ENCORE.* pe=(?!.*ENCORE))/)(c)) },
	{ id: 'dancer', why: 'Dancer does not copy moves that do damage', test: c => logged('[from] ability: Dancer')(c) || (logged('|ability: Dancer')(c) && (logged('|cant|')(c) || c.log.slice(c.log.findIndex(l => l.includes('|ability: Dancer'))).some(l => l.endsWith('[from] confusion')))) },
	{ id: 'bounced whirlwind', why: 'Magic Bounce does not reflect Whirlwind, Roar or Dragon Tail', test: c => /\|(Whirlwind|Roar)\|[^|]*\|\[from\] ability: Magic Bounce/.test(c.log.join('\n')) },
	{ id: 'trapped by a fainted pokemon', why: 'trapping ends when the trapper is replaced', test: c => onlyState(/ volatiles:.*TRAPPED/)(c) && c.battle.sides.some(s => s.active[0].fainted) },
	{ id: 'locked into a move without pp', why: 'Showdown updates disabled moves at the start of a turn', test: c => onlyState(/ disabled:/)(c) && !logged('|move|')(c) },
	{ id: 'anger shell and sitrus berry', why: 'a Sitrus Berry can be eaten before Anger Shell activates', test: c => active(p => p.ability === 'angershell')(c) && logged('|Sitrus Berry|')(c) },
	{ id: 'fake out after a turn without moving', why: 'the engine only knows which move was used last', test: logged('only works on your first turn out') },
	{ id: 'toxic spikes under a fainted pokemon', why: 'hazards activate in the order they were set', test: c => onlyState(/toxic_spikes/)(c) && c.log.some(l => /\|0 fnt\|\[from\] (Spikes|Stealth Rock)/.test(l)) },
	{ id: 'berry eaten when unnerve leaves', why: 'berries are only eaten around moves and at the end of the turn', test: c => c.active.some(p => ['unnerve', 'asoneglastrier', 'asonespectrier'].includes(p.ability)) && logged('|-enditem|')(c) && c.log.some(l => l.includes('Berry|[eat]')) && onlyState(/ (hp|item):/)(c) },
	{ id: 'boost after a knockout at the lowest or highest stage', why: 'boosts from a knockout are applied before the stat drop of the move', test: c => active(p => ['soulheart', 'moxie', 'chillingneigh', 'grimneigh', 'beastboost', 'asoneglastrier', 'asonespectrier'].includes(p.ability) && Object.values(p.boosts).some(b => b <= -5 || (b >= 5 && logged('|-unboost|')(c))))(c) && logged('|faint|')(c) && onlyState(/ boost /)(c) },
	{ id: 'weak armor at the highest stage', why: 'boosts after a hit are applied before the stat drop of the move', test: c => logged('|Weak Armor|boost')(c) && onlyState(/ boost spe: ps=6 pe=5/)(c) },
	{ id: 'knock off into pickpocket', why: 'Pickpocket acts before Knock Off removes the item', test: c => logged('|Knock Off|')(c) && logged('ability: Pickpocket')(c) },
	{ id: 'multi hit move that breaks a disguise', why: 'the later hits do no damage', test: c => logged('-hitcount|')(c) && (logged('|ability: Ice Face')(c) || logged('|ability: Disguise')(c)) },
	{ id: 'cute charm', why: 'Attract is not implemented', test: c => /Attract/.test(c.log.join('')) },
	{ id: 'alluring voice', why: 'stat raises this turn are not tracked', test: c => /\|(Alluring Voice|Burning Jealousy)\|/.test(c.log.join('')) && onlyState(/volatiles|status|confusion/)({ details: c.details.filter(d => !(logged('[from] brn')(c) && / active hp:/.test(d))) }) },
	{ id: 'confusion on waking up', why: 'confusion cannot end on the turn its Pokemon wakes up', test: c => /-curestatus\|[^|]*\|slp/.test(c.log.join('\n')) && logged('|confusion')(c) },
	{ id: 'terapagos', why: 'needs an instruction that changes max HP, and the Stellar type', test: c => active(p => p.species.baseSpecies === 'Terapagos')(c) || logged('ability: Tera Shell')(c) || logged('ability: Tera Shift')(c) },
	{ id: 'shell side arm tie', why: 'Showdown picks a random category if both do the same damage', test: c => (only(/damage SHELLSIDEARM/)(c) || (logged('Physical Shell Side Arm')(c) && logged('|-damage|')(c) && onlyState(/ active hp:/)(c) && c.log.some(l => /\[from\] (item: Rocky Helmet|ability: (Rough Skin|Iron Barbs))/.test(l)))) && c.battle.sides.some(s => { const stat = (p, id) => p.getStat(id, false, true); const [user, target] = [s.active[0], s.foe.active[0]]; return Math.abs(stat(user, 'atk') * stat(target, 'spd') / (stat(user, 'spa') * stat(target, 'def')) - 1) < 0.02; }) },
	{ id: 'future sight misses', why: 'there are no branches at the end of the turn', test: c => c.log.some((l, i) => /^\|-end\|.*move: Future Sight/.test(l) && /^\|-miss\|/.test(c.log[i + 1] || '')) },
	{ id: 'terrain from future sight', why: 'a terrain that starts at the end of the turn is already active that turn', test: c => logged('move: Future Sight')(c) && logged('ability: Seed Sower')(c) },
	{ id: 'booster energy boost under sun', why: 'the state does not say whether a boost came from Booster Energy', test: c => onlyState(/volatiles:.*(PROTOSYNTHESIS|QUARKDRIVE)/)(c) && active(p => p.volatiles.protosynthesis?.fromBooster || p.volatiles.quarkdrive?.fromBooster)(c) },
	{ id: 'disguise on a miss', why: 'formes change before the accuracy check', test: c => logged('|-miss|')(c) && active(p => ['disguise', 'iceface'].includes(p.ability))(c) },
];
