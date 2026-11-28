# The "light on your Mac" block, kept off the page

Ready to go into `site/index.html` once the v3 measurements exist. **No figure here is real**:
every `{…}` is to be replaced by a measured value, with the Mac and the method, as in `docs/BENCH.md`.
Until then the block stays out of the page.

Where: in `site/index.html`, between the `cleans` section and the `install` section.

```html
<section class="footprint" aria-labelledby="footprint-title">
  <div class="wrap">
    <h2 id="footprint-title" class="section-title" data-i18n="foot.title">Light on your Mac</h2>
    <dl class="footprint-figures">
      <div><dt data-i18n="foot.cpu">CPU, panel closed</dt><dd>{cpu-closed} %</dd></div>
      <div><dt data-i18n="foot.mem">Memory</dt><dd>{memory} MB</dd></div>
      <div><dt data-i18n="foot.size">App size</dt><dd>{bundle} MB</dd></div>
    </dl>
    <p class="aside" data-i18n="foot.how">Measured over {duration} on {mac}, with the panel closed. The method is in docs/BENCH.md.</p>
  </div>
</section>
```

CSS to add to `site/style.css`:

```css
.footprint-figures { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; margin: 32px 0 0; }
.footprint-figures div { padding: 22px; border-radius: var(--radius); border: 1px solid var(--hair); }
.footprint-figures dt { color: var(--muted); font-size: 15px; }
.footprint-figures dd { margin: 6px 0 0; font-size: 34px; font-weight: 750; font-variant-numeric: tabular-nums; }
@media (max-width: 640px) { .footprint-figures { grid-template-columns: 1fr; } }
```

Strings for `site/i18n.js` (the `{…}` stay placeholders until measured):

| key | fr | es | ko |
| --- | --- | --- | --- |
| `foot.title` | Léger pour votre Mac | Ligero para tu Mac | Mac에 부담 없이 |
| `foot.cpu` | Processeur, panneau fermé | CPU, con el panel cerrado | CPU (패널을 닫았을 때) |
| `foot.mem` | Mémoire | Memoria | 메모리 |
| `foot.size` | Taille de l'app | Tamaño de la app | 앱 크기 |
| `foot.how` | Mesuré pendant {duration} sur {mac}, panneau fermé. La méthode est dans docs/BENCH.md. | Medido durante {duration} en {mac}, con el panel cerrado. El método está en docs/BENCH.md. | {mac}에서 패널을 닫은 채 {duration} 동안 측정했습니다. 측정 방법은 docs/BENCH.md에 있습니다. |
