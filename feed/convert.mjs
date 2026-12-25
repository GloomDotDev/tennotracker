import 'reflect-metadata';
import { readFile, writeFile } from 'node:fs/promises';
import WorldState from 'warframe-worldstate-parser';

// Backup for api.warframestat.us: turns the game's own world state into the parts the site uses.
// Usage: node convert.mjs worldState.json feed.json
const [from, to] = process.argv.slice(2);
const world = await WorldState.build(await readFile(from, 'utf8'));
const { alerts, sortie, archonHunt, voidTrader } = JSON.parse(JSON.stringify(world));
// Stop here, keeping the last good copy, if the answer does not look like a world state.
if (!Array.isArray(alerts) || !sortie?.expiry || !world.timestamp) throw new Error('world state is incomplete');
await writeFile(
  to,
  JSON.stringify({ updated: new Date(world.timestamp).toISOString(), alerts, sortie, archonHunt, voidTrader }),
);
