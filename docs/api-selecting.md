# Python API: Selecting and reading pages

Every public name in this part of `netweir`, generated from the package itself. [The guide](selecting.md) shows them at work.

## `netweir.Node`

```python
class Node:
    def __init__(): ...
```

A node in a parsed document: an element, a piece of text, a comment, or
the document itself.

| Member | What it does |
|---|---|
| `append(child: Node \| str) -> None` | Adds a node or a string as the last child. A node already on the page moves. |
| `article(base_url: str \| None=None) -> Article` | The article on the page: its main content's text and HTML, and the title, byline, date, lead image and language the page gives for it, as a netweir.Article. |
| `attr(name: str) -> str \| None` |  |
| `attrs` |  |
| `children` | Child nodes of every kind, in order. |
| `chunks(base_url: str \| None=None, max_chars: int=2000, *, overlap: int=0, main_only: bool=True) -> list[Chunk]` | The node's Markdown cut into chunks for retrieval (see netweir_dom::chunk), as `netweir.Chunk`s: links absolute against `base_url`, and ids and each chunk's `url` made from it. With main_only=True, the main content's, or the whole node's when there's no main content. |
| `clean_text(main_only: Literal[False]=False) -> str`<br>`clean_text(main_only: bool) -> str \| None` | The text a reader sees, a blank line between blocks and a line per list item and table row. With main_only=True, only the main content without its boilerplate, or None when there's no main content. |
| `contents` | Beautiful Soup's name for `children`. |
| `css(query: str, track: str \| None=None) -> Selection` | Runs a CSS query. With `track`, the element is followed by that name through redesigns (see netweir.track). |
| `css_path() -> str \| None` | A short CSS selector that finds this element again, and only it, in this document; None for anything but an element. |
| `decompose() -> None` | Removes the node from the page. A handle to it, or to anything in it, still reads what was removed. |
| `descendants` | Every node below this one, in document order. |
| `extract() -> Node` | Removes the node from the page and returns it, to keep or put back elsewhere. |
| `find(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, recursive: bool=True, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` | The first descendant (or child, with recursive=False) that matches. |
| `find_all(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, recursive: bool=True, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` | Every descendant (or child, with recursive=False) that matches. |
| `find_all_next(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` |  |
| `find_all_previous(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` |  |
| `find_next(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` |  |
| `find_next_sibling(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` |  |
| `find_next_siblings(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` |  |
| `find_parent(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` |  |
| `find_parents(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` |  |
| `find_previous(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` |  |
| `find_previous_sibling(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, class_: Filter=None, **kwargs: Filter) -> Node \| None` |  |
| `find_previous_siblings(name: Filter=None, attrs: dict[str, Filter] \| Filter=None, string: Filter=None, limit: int \| None=None, class_: Filter=None, **kwargs: Filter) -> list[Node]` |  |
| `find_similar(threshold: float=0.5) -> Selection` | The other elements on the page that look like this one: same tag, same tags on the way up, and at least `threshold` of their attribute names and classes in common. In document order. |
| `get(name: str) -> str \| None`<br>`get(name: str, default: object) -> object` | An attribute's value, or `default` if the element doesn't have it. |
| `get_text(separator: str='', strip: bool=False) -> str` | Text below this node (scripts, styles and templates left out), pieces joined by `separator`; with strip=True each piece is trimmed and empty ones are dropped. |
| `html` | The node as HTML. |
| `insert(position: int, child: Node \| str) -> None` | Adds a node or a string at `position` among the children (text included, as in `contents`); past the end appends, negative counts from the end. |
| `jmespath(expression: str) -> Any` | The node's text read as JSON (a `<script type="application/json">`, say), searched with a JMESPath expression. |
| `js_data(name: str \| None=None) -> Any` | Data kept in the `<script>` elements at and below this node. With `name`, the value assigned to it (`window.name = {...}`, `var name = [...]`, `"name": {...}`, or a JSON script with that id), or None. Without, a list of every object and array in every script. |
| `kind` | "element", "text", "comment", "document" or "doctype". |
| `main_content() -> Node \| None` | The element holding the main content at and below this node (an article, a post, a product's description), or None when no part of it stands out, as on a listing. |
| `markdown(base_url: str \| None=None, main_only: Literal[False]=False) -> str`<br>`markdown(base_url: str \| None, main_only: bool) -> str \| None` | The node as Markdown, links and images absolute against `base_url`. With main_only=True, only the main content without its boilerplate, or None when there's no main content. |
| `metadata(base_url: str \| None=None) -> dict[str, Any]` | The structured data the page carries about itself: a dict with "json_ld", "microdata", "opengraph", "twitter" and "dublin_core". Relative URLs in microdata are made absolute against `base_url`. |
| `name` | Beautiful Soup's name for `tag`. |
| `new_tag(name: str, attrs: dict[str, object] \| None=None, string: str \| None=None, **kwattrs: object) -> Node` | A new element for this page, not yet placed: add it with append(), insert() or replace_with(). Attributes come from `attrs` and keyword arguments (`class_` for class); `string` is its text. |
| `next_element` | The next node in document order, of any kind. |
| `next_sibling` |  |
| `next_siblings` |  |
| `page_type(url: str \| None=None) -> Literal['product', 'product-list', 'job-posting', 'job-posting-navigation', 'article', 'article-list', 'forum-thread', 'business-place', 'real-estate', 'social-media-post', 'serp', 'other']` | What the page holds: "product", "product-list", "job-posting", "job-posting-navigation", "article", "article-list", "forum-thread", or "other" when it looks like none of them. `url` is the page's, which its links are relative to. |
| `parent` |  |
| `parents` | Ancestors, nearest first. |
| `prettify() -> str` | The node as indented HTML, a tag or piece of text to a line. |
| `previous_element` |  |
| `previous_sibling` |  |
| `previous_siblings` |  |
| `records(url: str \| None=None) -> Records \| None` | The page's main repeated region (table rows, cards, list entries) as a netweir.Records, or None when nothing repeats. `url` is the page's, which links and images are made absolute against. |
| `register_namespace(prefix: str, uri: str) -> None` | Binds `prefix` to the namespace `uri` for XPath queries from this node, and from the nodes and selections they give, as parsel's `register_namespace` does. |
| `remove_namespaces() -> None` | Takes every element and attribute of the document out of its namespace, so plain names match them: `//entry` rather than `//atom:entry`. Changes the whole document, for every node of it, as parsel's `remove_namespaces` does. Nothing happens to HTML. |
| `replace_with(*items: Node \| str) -> Node` | Puts the nodes or strings given where this node is, and returns this node, now removed. |
| `select(css: str) -> list[Node]` | Elements matching a CSS selector, as a list. |
| `select_one(css: str) -> Node \| None` |  |
| `string` | The text of a node whose only content is one piece of text, else None. |
| `tag` | Lowercase tag name; None for anything but an element. |
| `text` | The text below this node, without the contents of scripts, styles and templates (as Beautiful Soup's `.text`). |
| `tracked(kind: Literal['css', 'xpath'], query: str, name: str, store: TrackStore, site: str, threshold: float) -> Selection` | The query's results, following the element as `name` on `site` through redesigns: when the query finds it, its fingerprint is saved in `store`; when it doesn't, the most similar element is used if it scores at least `threshold`. Used by css(track=...) and xpath(track=...). |
| `type` | "xml" for a node of an XML document, "html" otherwise, as parsel's `Selector.type`. |
| `unwrap() -> Node` | Replaces the node with what's in it, and returns it, now removed and empty. |
| `xpath(query: str, track: str \| None=None, namespaces: Mapping[str, str] \| None=None, **variables: str \| int \| float \| bool) -> Selection` | Runs an XPath 1.0 query with this node as the context. Keyword arguments bind `$variables`; `namespaces` (a dict of prefix to URI) binds prefixes for this query, besides those registered with `register_namespace`; `track` follows the element through redesigns, as css(track=...) does. |

## `netweir.Selection`

```python
class Selection:
    def __init__(): ...
```

The results of a query, in document order. Indexing gives a Node for an
element or comment and a str for text and attribute values.

| Member | What it does |
|---|---|
| `attrib` | The first element's attributes; empty if there is none. |
| `css(query: str) -> Selection` | Runs `query` below every element in this selection. |
| `extract() -> list[str]` | parsel's older name for `getall`. |
| `extract_first() -> str \| None`<br>`extract_first(default: _D) -> str \| _D` | parsel's older name for `get`. |
| `get() -> str \| None`<br>`get(default: _D) -> str \| _D` | The first result as a string, or `default` if there are none. |
| `getall() -> list[str]` | Every result as a string. |
| `jmespath(expression: str) -> list[Any]` | Each result read as JSON (an element's text, or the string) and searched with a JMESPath expression: a list of what each gives, leaving out results that give nothing (None). |
| `re(pattern: str \| re.Pattern[str], replace_entities: bool=True) -> list[str]` | Every match of `pattern` in every result, as parsel does it: whole matches, the groups when the pattern has them, or only the first match's `extract` group. Entities other than `&lt;` and `&amp;` are decoded unless `replace_entities` is false. |
| `re_first(pattern: str \| re.Pattern[str], *, replace_entities: bool=True) -> str \| None`<br>`re_first(pattern: str \| re.Pattern[str], default: _D, replace_entities: bool=True) -> str \| _D` | The first `re()` match, or `default`. |
| `register_namespace(prefix: str, uri: str) -> None` | Binds `prefix` to `uri` for queries from this selection, and from the nodes in it, as on a parsel Selector (XMLFeedSpider hands each node to parse_node as a selection of one). |
| `relocated` | With track=: whether the selector missed and these results were found by similarity instead. |
| `remove_namespaces() -> None` | Takes every element and attribute of the document out of its namespace, as `Node.remove_namespaces()` does. |
| `score` | With track=: 1.0 when the selector matched, the similarity (0 to 1) when the results were relocated, the nearest candidate's score when nothing was similar enough, and None when there was nothing to look for. |
| `xpath(query: str, namespaces: Mapping[str, str] \| None=None, **variables: str \| int \| float \| bool) -> Selection` | Runs an XPath query from every element in this selection, with the namespaces its nodes have and any given in `namespaces`. |

## `netweir.parse`

```python
def parse(
    html: str,
    timeout: float | None=None,
    type: Literal['html', 'xml'] | None=None,
    recover: bool=False,
) -> Node: ...
```

Parses an HTML document, or with `type="xml"` an XML one, and returns
its root node.

With `timeout` (seconds), gives up and raises ParseTimeout on pages that
take longer, such as deeply nested hostile markup. XML that isn't
well-formed raises XMLError, unless `recover` is true: then what can be
repaired is, and a warning says what.

## `netweir.css`

```python
def css(
    query: str,
    *,
    re: str | None = None,
    into: Callable[[Any], Any] | None = None,
    all: bool = False,
    strip: bool = False,
    default: Any = None,
    track: str | None = None,
) -> Field: ...
```

A field found by a CSS query (with ``::text`` and ``::attr()``).

The value is the first result, as ``get()`` gives it, or every result with
``all=True`` (an empty list when nothing matches; ``default`` is then
not used). ``re`` keeps what the pattern matches (its first group if it
has one), in Rust's regex syntax. ``strip`` trims whitespace. ``into`` of
``int``, ``float``, ``bool`` or ``str`` converts in Rust; a value that
won't convert becomes None, with a warning. Any other callable is applied
to the finished value in Python. Nothing found gives ``default``.
``track`` follows the element through redesigns under that name (see
``Page.css``).

## `netweir.xpath`

```python
def xpath(
    query: str,
    *,
    re: str | None = None,
    into: Callable[[Any], Any] | None = None,
    all: bool = False,
    strip: bool = False,
    default: Any = None,
    track: str | None = None,
) -> Field: ...
```

A field found by an XPath 1.0 query; see ``css`` for the options.

## `netweir.jmespath`

```python
def jmespath(expression: str, data: Any) -> Any: ...
```

``data`` (dicts, lists and plain values, as ``json.loads`` or
``js_data`` give them) searched with a JMESPath expression.

## `netweir.js_data`

```python
def js_data(text: str, all: bool=False) -> Any: ...
```

The first JavaScript object or array literal in `text`, as Python
values, or None. With all=True, a list of every one, in order.

## `netweir.markdown`

```python
def markdown(
    query: str | None = None,
    *,
    main_only: bool = False,
    all: bool = False,
    default: Any = None,
) -> Field: ...
```

A field holding an element's Markdown, as ``Node.markdown`` gives
it, with links made absolute against the page: the first element the
CSS ``query`` finds, or the whole page without one. ``main_only`` keeps
only the main content, without its boilerplate; a page without main
content gives ``default``. ``all`` gives one per element found.

## `netweir.clean_text`

```python
def clean_text(
    query: str | None = None,
    *,
    main_only: bool = False,
    all: bool = False,
    default: Any = None,
) -> Field: ...
```

A field holding an element's text as a reader sees it, as
``Node.clean_text`` gives it; the options are as for ``markdown``.

## `netweir.chunks`

```python
def chunks(
    query: str | None = None,
    *,
    max_chars: int = 2000,
    overlap: int = 0,
    main_only: bool = True,
    default: Any = None,
) -> Field: ...
```

A field holding an element's Markdown in chunks for retrieval, as
``page.chunks`` cuts it: a list of dicts as ``Chunk.to_dict`` gives
them. The first element the CSS ``query`` finds, or the whole page
without one; ``main_only`` takes its main content, or all of it when
it has none.

## `netweir.Chunk`

```python
class Chunk:
    def __init__(
        id: str,
        text: str,
        headings: tuple[str, ...],
        index: int,
        url: str | None,
    ) -> None: ...
```

A piece of a page's Markdown, sized for retrieval, from
``page.chunks()`` or a node's ``chunks()``.

``id`` is the same for the same chunk of the same page from crawl to
crawl, so a store can skip what it already holds; a change to one
section leaves the other sections' ids alone. ``headings`` are the
headings the chunk sits under, outermost first. ``index`` is its place
among the page's chunks, from 0.

| Member | What it does |
|---|---|
| `to_dict() -> dict` | The chunk as a dict, for JSON: ``id``, ``text``, ``headings`` (a list), ``index`` and ``url``. |
| `to_langchain() -> Any` | The chunk as a LangChain ``Document``, with its id, and its URL, headings and index as metadata. Needs ``langchain-core``. |
| `to_llamaindex() -> Any` | The chunk as a LlamaIndex ``TextNode``, with its id, and its URL, headings and index as metadata. Needs ``llama-index-core``. |

## `netweir.SelectorError`

The CSS selector could not be parsed.

A subclass of `ValueError`.

## `netweir.XPathError`

The XPath expression could not be parsed or evaluated.

A subclass of `ValueError`.

## `netweir.XMLError`

The document isn't well-formed XML. `line` and `column` (both from 1) say where, and `reason` what's wrong.

A subclass of `ValueError`.

## `netweir.ParseTimeout`

Parsing took longer than the timeout.

A subclass of `TimeoutError`.
