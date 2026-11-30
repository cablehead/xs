# cross.stream Documentation

The official documentation site for **xs** - an event stream store for personal, local-first use.

The docs are plain Markdown files in `src/content/docs/`. [http-nu](https://github.com/cablehead/http-nu) serves them: `serve.nu` reads each page's Markdown when it's asked for and lays it out on the server, with `markdown.nu` turning the Markdown into HTML. The explanation page *Markdown as data* says how.

## Content Organization (Diataxis)

Documentation follows the [Diataxis](https://diataxis.fr/) framework. Place new
pages in the section that matches their purpose:

| Section           | Purpose                                        |
| :---------------- | :--------------------------------------------- |
| Getting Started   | First-run orientation (install, first stream)   |
| Tutorials         | Learning-oriented walkthroughs                  |
| How-to Guides     | Goal-oriented recipes for specific tasks        |
| Explanation        | Understanding-oriented background and concepts  |
| Reference         | Information-oriented API and topic docs          |

When in doubt, ask: "Is the reader *learning* (tutorial), *doing* (how-to),
*understanding* (explanation), or *looking something up* (reference)?"

## Running the docs

From the repository root, serve the whole site, the splash page at `/` and the docs at `/docs/`:

```bash
http-nu --datastar :3021 www/serve.nu
```

Then open http://localhost:3021/docs/. Pages are read on every request, so an edit to a page shows on reload.

## Checks

CI runs both on every pull request that touches the docs:

```bash
nu www/docs/check-site.nu http://localhost:3021
nu www/docs/check-examples.nu (which xs | get path.0)
nu www/stellar.nu check
```

`www/stellar.nu check` fails on any CSS custom property the site uses that nothing defines. `stellar.css` holds only the values the site uses: after changing `stellar.config.json` or the site's CSS, run `nu www/stellar.nu build` to write it again. `check-site.nu` loads every page and follows every link and image between them. `check-examples.nu` runs each page's Nushell examples against a fresh xs store and compares the output with what the page shows.
