# Tutorial: crawl with a checkpoint

About 10 minutes. You'll stop a crawl partway, start it again, and finish
with every book in the file exactly once, nothing fetched twice.

**You need:** the spider from [Tutorial: your first spider](tutorial-first-spider.md),
saved as `books.py`.

## Why

A long crawl stops for reasons that aren't yours: a laptop lid, a deploy, a
`kill -9`. Without a checkpoint, the next run starts from the first page. With
one, it carries on where it stopped.

## 1. Run part of the crawl

Give the crawl a checkpoint folder, and for this tutorial stop it after 300
books, as if it had been interrupted:

```shell
netweir crawl books.py -o books.jsonl -s checkpoint=crawls/books -s max_items=300
wc -l books.jsonl
```

```
300 books.jsonl
```

The crawl's state is in `crawls/books/crawl.sqlite3`: the pages it fetched,
the requests still waiting, and the items it wrote.

## 2. Run it again

Same command, same checkpoint, no limit:

```shell
netweir crawl books.py -o books.jsonl -s checkpoint=crawls/books
wc -l books.jsonl
```

```
1000 books.jsonl
```

The second run fetched only what the first hadn't, and added to the file
rather than starting it over. Check that no book is in it twice:

```shell
python -c "import json; urls = [json.loads(l)['url'] for l in open('books.jsonl')]; print(len(urls), len(set(urls)))"
```

```
1000 1000
```

It works the same after Ctrl-C, a crash or `kill -9`: Netweir's tests kill a
crawl at random moments and check exactly this.

## 3. Start over

The checkpoint remembers the crawl until you delete it. To crawl from
scratch, remove the folder:

```shell
rm -rf crawls/books
```

## Next

- Every rule a resumed crawl follows: [Self-healing: checkpoints](self-healing.md#checkpoints).
- One crawl shared by several machines: [One crawl, many machines](distributed.md).
