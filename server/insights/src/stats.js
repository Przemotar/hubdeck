// The numbers for the dashboard: each installation counts once, by its newest report in the window.

const LAST = `WITH last AS (
  SELECT install, body, max(week) week FROM reports
  WHERE week >= ?1 AND coalesce(json_extract(body, '$.test'), 0) = ?2 GROUP BY install
)`;

/** `recent`: the first week that counts as "now"; `since`: the first week of the line over time. */
export async function stats(db, recent, since, test) {
  const t = test ? 1 : 0;
  const one = (field) => db.prepare(`${LAST} SELECT json_extract(body, '$.${field}') name, count(*) installs FROM last GROUP BY name ORDER BY installs DESC`).bind(recent, t);
  const list = (field) => db.prepare(`${LAST} SELECT j.value name, count(*) installs FROM last, json_each(last.body, '$.${field}') j GROUP BY name ORDER BY installs DESC`).bind(recent, t);
  const queries = {
    weeks: db.prepare("SELECT week, count(*) installs FROM reports WHERE week >= ?1 AND coalesce(json_extract(body, '$.test'), 0) = ?2 GROUP BY week ORDER BY week").bind(since, t),
    installs: db.prepare(`${LAST} SELECT count(*) n FROM last`).bind(recent, t),
    versions: one("version"),
    systems: one("os"),
    languages: one("language"),
    presets: db.prepare(`${LAST} SELECT j.key name, count(*) installs, sum(json_extract(j.value, '$.minutes') > 0) shownBy, sum(json_extract(j.value, '$.minutes')) minutes, sum(json_extract(j.value, '$.picked')) picked
      FROM last, json_each(last.body, '$.shown') j GROUP BY name ORDER BY minutes DESC`).bind(recent, t),
    worn: list("presets"),
    saverMinutes: db.prepare(`${LAST} SELECT j.key name, count(*) installs, sum(j.value) minutes FROM last, json_each(last.body, '$.saverMinutes') j GROUP BY name ORDER BY minutes DESC`).bind(recent, t),
    layers: list("layers"),
    savers: list("savers"),
    features: list("features"),
    modules: db.prepare(`${LAST} SELECT j.key name, count(*) installs FROM last, json_each(last.body, '$.modules') j WHERE j.value > 0 GROUP BY name ORDER BY installs DESC`).bind(recent, t),
    actions: db.prepare(`${LAST} SELECT j.key name, count(*) installs, sum(json_extract(j.value, '$.used') > 0) usedBy, sum(json_extract(j.value, '$.used')) used, sum(json_extract(j.value, '$.failed')) failed,
        coalesce(sum(json_extract(j.value, '$.minutes')), 0) minutes, coalesce(sum(json_extract(j.value, '$.dialMinutes')), 0) dialMinutes
      FROM last, json_each(last.body, '$.actions') j GROUP BY name ORDER BY usedBy DESC, installs DESC`).bind(recent, t),
    places: db.prepare(`${LAST} SELECT j.key name, count(*) installs, sum(j.value) times FROM last, json_each(last.body, '$.places') j GROUP BY name ORDER BY times DESC`).bind(recent, t),
    steps: db.prepare(`${LAST} SELECT j.key name, count(*) installs, sum(j.value) times FROM last, json_each(last.body, '$.steps') j WHERE j.value > 0 GROUP BY name ORDER BY name`).bind(recent, t),
    firstStarts: db.prepare(`${LAST} SELECT json_extract(body, '$.firstStart') name, count(*) installs FROM last WHERE json_extract(body, '$.firstStart') IS NOT NULL GROUP BY name ORDER BY name`).bind(recent, t),
    programs: db.prepare(`${LAST} SELECT j.key name, count(*) installs FROM last, json_each(last.body, '$.programs') j GROUP BY name ORDER BY installs DESC`).bind(recent, t),
    starts: db.prepare(`${LAST} SELECT json_extract(body, '$.start') name, count(*) installs FROM last WHERE json_extract(body, '$.start') IS NOT NULL GROUP BY name ORDER BY installs DESC`).bind(recent, t),
    errors: db.prepare(`${LAST} SELECT j.key name, json_extract(last.body, '$.version') version, count(*) installs, sum(j.value) times FROM last, json_each(last.body, '$.errors') j GROUP BY name, version ORDER BY installs DESC, times DESC LIMIT 60`).bind(recent, t),
    faults: db.prepare(`${LAST} SELECT j.key name, json_extract(last.body, '$.version') version, count(*) installs, sum(j.value) times, max(j.value) most FROM last, json_each(last.body, '$.faults') j WHERE j.value > 0 GROUP BY name, version ORDER BY installs DESC, times DESC LIMIT 80`).bind(recent, t),
    clicks: db.prepare("SELECT day, what, n FROM clicks ORDER BY day DESC LIMIT 60"),
    messages: db.prepare("SELECT day, count(*) n FROM feedback GROUP BY day ORDER BY day DESC LIMIT 60"),
    crashes: db.prepare("SELECT place name, version, count(*) times, max(day) last, body sample FROM crashes GROUP BY place, version ORDER BY last DESC, times DESC LIMIT 40"),
  };
  const names = Object.keys(queries);
  const results = await db.batch(Object.values(queries));
  const out = Object.fromEntries(names.map((n, i) => [n, results[i].results]));
  out.installs = out.installs[0].n;
  out.crashes = out.crashes.map((c) => ({ ...c, sample: JSON.parse(c.sample).text }));
  out.recent = recent;
  return out;
}
