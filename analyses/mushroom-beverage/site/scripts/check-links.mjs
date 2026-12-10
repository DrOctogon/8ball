// Build check: every local link in every built HTML page must resolve to a file in dist/.
import fs from 'node:fs';
import path from 'node:path';

const dist = path.resolve('dist');
const pages = fs.readdirSync(dist, { recursive: true }).filter((f) => f.endsWith('.html'));
const broken = [];
for (const page of pages) {
  const html = fs.readFileSync(path.join(dist, page), 'utf8');
  for (const [, ref] of html.matchAll(/(?:href|src)="([^"#?]+)[^"]*"/g)) {
    if (/^[a-z]+:|^\/\//i.test(ref)) continue;
    const base = ref.startsWith('/') ? dist : path.dirname(path.join(dist, page));
    let target = path.join(base, decodeURIComponent(ref));
    if (fs.existsSync(target) && fs.statSync(target).isDirectory()) target = path.join(target, 'index.html');
    if (!fs.existsSync(target)) broken.push(`${page} -> ${ref}`);
  }
}
if (broken.length) {
  console.error(`broken links:\n${broken.join('\n')}`);
  process.exit(1);
}
console.log(`links ok in ${pages.length} pages`);
