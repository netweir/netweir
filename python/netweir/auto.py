# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Items read from a page without selectors.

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
"""

from __future__ import annotations

from netweir._rules import Item


class Product(Item):
    """A product page's product: name, price, currency, stock, codes,
    brand, images, rating, breadcrumbs, variants and more."""

    _schema = "product"


class ProductList(Item):
    """A category or search page's products, breadcrumbs and next page."""

    _schema = "product-list"


class ProductNavigation(Item):
    """Where a category page leads: subcategories, products, next page."""

    _schema = "product-navigation"


class JobPosting(Item):
    """A job advert: title, organisation, location, salary, dates and
    description."""

    _schema = "job-posting"


class Article(Item):
    """An article in the common schema's shape: headline, authors, dates,
    images, body. (``page.article()`` gives ``netweir.Article``, a
    different and simpler shape.)"""

    _schema = "article"


class ArticleList(Item):
    """A blog's or a news site's list of articles: each one's headline,
    link, date, authors, image and teaser."""

    _schema = "article-list"


class ArticleNavigation(Item):
    """Where a list of articles leads: the articles, and the next page."""

    _schema = "article-navigation"


class JobPostingNavigation(Item):
    """Where a jobs board or a search for jobs leads: the adverts, and
    the next page."""

    _schema = "job-posting-navigation"


class ForumThread(Item):
    """A forum thread: its topic, and each post's text, date and
    reactions."""

    _schema = "forum-thread"


class BusinessPlace(Item):
    """A shop's, restaurant's or other business's page: name, address,
    phone, opening hours, rating, categories and more."""

    _schema = "business-place"


class RealEstate(Item):
    """A house, flat or plot for sale or to rent: price, rooms, floor
    area, address and more."""

    _schema = "real-estate"


class SocialMediaPost(Item):
    """A single social media post: its text, date, hashtags, media,
    reactions and what the page says about its author."""

    _schema = "social-media-post"


class Serp(Item):
    """A search engine's results page: each organic result's title, link,
    excerpt and rank. ``metadata`` adds the query and the count of
    results the page states."""

    _schema = "serp"


class PageContent(Item):
    """Any page's content: its main text and the XPath of the element
    holding it, its headline and title, breadcrumbs, menus, pager and
    next page."""

    _schema = "page-content"


__all__ = [
    "Article",
    "ArticleList",
    "ArticleNavigation",
    "BusinessPlace",
    "ForumThread",
    "PageContent",
    "JobPosting",
    "JobPostingNavigation",
    "Product",
    "ProductList",
    "ProductNavigation",
    "RealEstate",
    "Serp",
    "SocialMediaPost",
]
