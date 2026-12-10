// Copy the slide deck and every local file the review page links to (followed through linked HTML pages)
// into public/, at the same relative paths, so no link needs rewriting. Run before astro dev/build.
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve('..'); // analyses/mushroom-beverage
const pub = path.resolve('public');
fs.rmSync(pub, { recursive: true, force: true });

const seen = new Set();
const queue = [path.join(root, 'review.html')];
while (queue.length) {
  const file = queue.pop();
  const html = fs.readFileSync(file, 'utf8');
  for (const [, ref] of html.matchAll(/(?:href|src)="([^"#?]+)[^"]*"/g)) {
    if (/^[a-z]+:|^\/\//i.test(ref)) continue; // external
    const target = path.resolve(path.dirname(file), decodeURIComponent(ref));
    // Only files inside the analysis folder are published.
    if (!target.startsWith(root + path.sep) || target.startsWith(path.resolve('.') + path.sep)) continue;
    if (seen.has(target) || !fs.existsSync(target) || !fs.statSync(target).isFile()) continue;
    seen.add(target);
    const dest = path.join(pub, path.relative(root, target));
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(target, dest);
    if (target.endsWith('.html')) queue.push(target);
  }
}
if (!seen.has(path.join(root, 'pricing-deck.html'))) throw new Error('review.html no longer links pricing-deck.html');
console.log(`synced ${seen.size} files to public/`);
