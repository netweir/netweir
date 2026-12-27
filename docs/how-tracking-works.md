# How a tracked selector finds its element again

A site ships a new build, `.price_color` becomes `.ProductPrice-amount`,
and a selector that worked for a year returns nothing. With
`track="price"`, Netweir finds the price anyway. This page is how: what
it remembers, how it scores the page's elements against that, and the
cases where it deliberately returns nothing. [Self-healing: tracked
selectors](self-healing.md#tracked-selectors) has how to use it; the
code is [`crates/netweir-dom/src/track.rs`](https://github.com/netweir/netweir/blob/main/crates/netweir-dom/src/track.rs).

## What it remembers

Each time a tracked selector matches, Netweir keeps a fingerprint of the
element: the things that tend to survive a redesign. Its tag, the start
of its text (the first 120 characters), its classes, id and attribute
names, the tags on the way down to it from the root, its parent's tag
and classes, the tags beside it, and the nearest text before it, which
is usually a label: the `UPC` in `<dt>UPC</dt><dd>a897fe39</dd>`, or the
title above a price.

It also learns, as pages go by, which of those change from page to page.
A product's price and name differ on every product page; the label
"Price" beside them doesn't. That distinction matters later.

Fingerprints are kept per site and name, in the crawl's checkpoint when
it has one and in `~/.netweir/tracks.db` otherwise, so the memory
outlives a run.

## How a candidate is scored

When the selector stops matching, every element of the same kind on the
page is scored from 0 to 1 against the fingerprint. "The same kind"
allows for the swaps redesigns make: an `h1` may become an `h2`, `b`
becomes `strong`, and the elements that just hold text (`p`, `span`,
`div`, `td`, `dd`, `li`) count as one kind. Each piece of evidence has a
weight:

| Evidence | Weight | Compared as |
|---|---|---|
| Text | 0.45 | edit distance; for text known to vary, its shape (digits as 0), so `£24.99` still looks like `£51.77` |
| Attributes | 0.15 | classes by shared three-letter pieces (so `ProductPrice` still shares `price`), the id, and which attributes it has |
| Text before it | 0.15 | edit distance; no evidence either way when one side has none |
| Path from the root | 0.10 | the longest run of tags in common |
| Parent | 0.10 | its tag, and its classes as above |
| Tags beside it | 0.05 | the share in common |

A different tag of the same kind costs 5%. The weights were tuned
against [twelve redesign pairs](https://github.com/netweir/netweir/tree/main/crates/netweir-dom/tests/fixtures/redesigns),
pages before and after the changes sites actually make (classes renamed
by a new build, wrappers added, tags swapped, lists reordered, prices
changed), until every case finds the right element at the default
threshold.

## When it says no

The best candidate is used if it scores at least `track_threshold`
(0.75). A tracker that guesses is worse than one that fails loudly, so
four rules make it return nothing rather than something plausible:

- **A label that changed.** If the text before the element never varied
  and now reads differently, the candidate scores 0, however alike it
  looks otherwise. The Shipping cell is not the Total cell.
- **A list that's still there.** If several elements still carry all of
  the remembered element's classes, the page didn't change: this item
  just doesn't have one (a sold-out product's price). Nothing is
  relocated.
- **A tie.** If two elements with the right shape score within 0.02 of
  each other, there's nothing to choose by, and it doesn't choose.
- **Below the threshold.** `score` on the result says how close the
  nearest candidate came, so you can see a near miss.

One rule bends the threshold the other way: when the element's text has
had the same numeric shape on every page (a price, a date) and the
candidate is the only element left with that shape, it may score up to
0.15 below the threshold. A rebuilt page moves a price's surroundings,
and being the only price left is evidence in itself.

## The limits

- **It needs a first match.** A fingerprint is taken when the selector
  works. A selector that never matched has nothing to find again.
- **One element, not a structure.** Each tracked query follows one
  element. A whole page rebuilt as something new, or data that moved
  into a script, is past what scoring can bridge.
- **Its own page only.** It scores the page in hand. When the content
  now needs JavaScript to appear, there's nothing to score until a
  browser renders it.

For the cases it can't bridge, a [repair
proposal](self-healing.md#repair-proposals) asks a language model, with
your own key, for a new selector, and Netweir checks the answer on the
page before it reports it. It never applies one itself.
