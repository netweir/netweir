# Python API: Extraction

Every public name in this part of `netweir`, generated from the package itself. [The guide](extraction.md) shows them at work.

## `netweir.auto`

Items read from a page without selectors.

Each class here is an ``Item`` with a fixed set of fields, named as in the
common item schema (in snake_case), that Netweir fills from the page's
structured data: JSON-LD, microdata and meta tags::

    product = page.extract(netweir.auto.Product)
    product["name"], product["price"], product["currency"]

Every item ends with ``metadata``: ``probability`` (how sure Netweir is
the page holds one of these, 0 to 1), ``date_downloaded``, ``sources``
(where each field came from) and ``validation_messages``.

When one field comes out wrong for a site, subclass and pin that field
with ``netweir.css`` or ``netweir.xpath``; the rest stay automatic::

    class Shop(netweir.auto.Product):
        price = netweir.css("span.sale", track="price")

A pinned field is read as that field (a price element gives ``"9.50"``)
unless it has ``into=``. Fields the type doesn't have are kept after its
own. Subclasses work in rules like any Item, without Python per page.

Names in it: `Article`, `ArticleList`, `ArticleNavigation`, `BusinessPlace`, `ForumThread`, `PageContent`, `JobPosting`, `JobPostingNavigation`, `Product`, `ProductList`, `ProductNavigation`, `RealEstate`, `Serp`, `SocialMediaPost`.

## `netweir.llm`

Fields a language model reads from a page, for pages no
``netweir.auto`` type covers. You describe the fields; Claude reads the
page's main content as Markdown and answers in exactly that shape.

Nothing here runs unless you call it, and each call sends the page to
Anthropic's API (or the cloud platform your ``client`` is for), billed to
your account. Needs the ``anthropic`` package: ``pip install
'netweir[llm]'``.

Names in it: `DEFAULT_MODEL`, `Error`, `Refused`, `extract`, `extract_async`.

## `netweir.Article`

```python
class Article:
    def __init__(
        title: str | None = None,
        byline: str | None = None,
        published: datetime.datetime | None = None,
        image: str | None = None,
        language: str | None = None,
        text: str | None = None,
        html: str | None = None,
    ) -> None: ...
```

What a page says about the article on it, each field None when the
page doesn't say.

``text`` is the main content as a reader sees it, paragraphs separated
by blank lines, and ``html`` the same content's HTML; both leave out
the boilerplate inside it (share buttons, related links, ads) and are
None when the page has no main content. ``published`` is a datetime,
read as ``parse_date`` reads it. ``image`` is absolute.

## `netweir.Price`

```python
class Price:
    def __init__(amount: Decimal, currency: str | None = None) -> None: ...
```

A price: ``amount`` as a Decimal and ``currency`` as written next to
it (``"£"``, ``"USD"``, ``"zł"``), or None. Exports as
``{"amount": "1234.50", "currency": "£"}``.

| Member | What it does |
|---|---|
| `code` | The ISO 4217 code, when the currency names only one: ``£`` is GBP, ``US$`` is USD, but ``$`` and ``¥`` are None. |

## `netweir.parse_price`

```python
def parse_price(text: str) -> Price | None: ...
```

The first price in ``text``, or None when there's no number in it.

``1,234.50``, ``1.234,50``, ``1 234,50`` and ``1'234.50`` are all
1234.50: the separator with one or two digits after it is the decimal
point.

## `netweir.parse_date`

```python
def parse_date(
    text: str,
    *,
    day_first: bool | None = None,
    now: datetime.datetime | datetime.date | None = None,
) -> datetime.datetime | None: ...
```

The date in ``text`` as a datetime, or None when it isn't one that's
fully understood.

A date with a zone gives an aware datetime, one without a naive one.
``day_first`` settles ``03/04/2026``: True reads it as 3 April, False
as March 4, and None (the default) reads a date written with dots
(``03.04.2026``) day first and one with slashes or dashes month first.
Relative phrases (``3 days ago``, ``yesterday``) count from ``now``,
the current time by default, and keep its zone; a ``date`` is its
midnight. Hours, minutes and seconds ago are elapsed time, so in a zone
with summer time ``1 hour ago`` is always an hour; days and longer are
on the calendar, so ``1 day ago`` is the same clock time yesterday.

## `netweir.parse_availability`

```python
def parse_availability(text: str) -> str | None: ...
```

"InStock" or "OutOfStock", or None when `text` doesn't say.

## `netweir.parse_gtin`

```python
def parse_gtin(text: str) -> dict[str, str] | None: ...
```

The product code in `text` as {type, value}, or None.

## `netweir.parse_rating`

```python
def parse_rating(text: str) -> dict[str, float | int | None] | None: ...
```

The rating in `text` as {rating_value, best_rating, review_count}, or
None.

## `netweir.parse_salary`

```python
def parse_salary(text: str) -> dict[str, str | None] | None: ...
```

The salary in `text` as {raw, value_min, value_max, rate_type,
currency, currency_raw}, or None.
