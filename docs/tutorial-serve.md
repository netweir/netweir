# Tutorial: run your spider as a service

About 10 minutes. You'll start `netweir serve`, schedule your spider as a
job with one `curl`, watch it run, and fetch what it found, all without a
terminal left open on the crawl.

**You need:** the spider from [Tutorial: your first spider](tutorial-first-spider.md),
saved as `books.py`, and `curl`.

## Why

`netweir crawl` in a cron job works until you need to know what's running
right now, where yesterday's log went, or how to stop one crawl without
killing the others. `netweir serve` keeps all that for you: each job runs
in its own process, waits its turn in a queue, and leaves its log, items
and stats behind to fetch later. If you've used scrapyd, it's the same
idea, and it speaks scrapyd's API where it can.

## Start the service

```shell
netweir serve --project shop=books.py
```

That names a project, `shop`, made of one spider file. The service
listens on `127.0.0.1:6800`, so only programs on this machine can reach
it, and keeps everything in `./netweir-serve`. Leave it running and open
a second terminal.

## Schedule a job

```shell
curl http://127.0.0.1:6800/schedule.json \
    -d project=shop -d spider=Books \
    -d setting=max_items=100 -d jobid=first
```

```
{"node_name": "box", "status": "ok", "jobid": "first"}
```

The spider's name is its class name, `Books`, since it doesn't set a
`name`. `setting=` takes any [setting](settings.md), exactly as
`netweir crawl -s` does; `max_items=100` keeps this run short. `jobid=`
names the job, so the URLs below are ones you can type; leave it out and
you get a random id.

## Watch it

```shell
curl "http://127.0.0.1:6800/listjobs.json?project=shop"
```

A few seconds in, the job is under `running`; then it moves to `finished`:

```
{"node_name": "box", "status": "ok", "pending": [], "running": [],
 "finished": [{"id": "first", "project": "shop", "spider": "Books",
   "log_url": "/logs/shop/Books/first.log",
   "items_url": "/items/shop/Books/first.jl",
   "outcome": "finished", ...}]}
```

`outcome` is `finished` when the crawl exited cleanly, `failed` when it
didn't, and `cancelled` or `lost` otherwise. For the numbers, ask for
the job's stats:

```shell
curl "http://127.0.0.1:6800/jobstats.json?job=first"
```

Among them: `"items": 100` and `"finish_reason": "max_items"`, the crawl
stopping where you told it to. While a job runs, the same call gives its
stats so far.

## Fetch what it found

```shell
curl http://127.0.0.1:6800/items/shop/Books/first.jl
```

```
{"title":"A Light in the Attic","price":"£51.77","upc":"a897fe39b1053632","stock":22,"url":"https://books.toscrape.com/catalogue/a-light-in-the-attic_1000/index.html"}
...
```

One book per line, 100 lines. The log is at `log_url`, and both can be
fetched while the job is still going.

## Stop one, carry on later

```shell
curl http://127.0.0.1:6800/schedule.json -d project=shop -d spider=Books \
    -d setting=checkpoint=books -d jobid=all
curl http://127.0.0.1:6800/cancel.json -d project=shop -d job=all
```

Cancelling stops the job the way Ctrl-C stops `netweir crawl`: the items
so far are closed off cleanly, and the checkpoint records where it got
to. Schedule it again with the same `checkpoint` (and a new `jobid`), and
it carries on from there instead of starting over.

## Where next

- [Running spiders as a service](serve.md) covers every endpoint,
  priorities, what survives a restart, and the options.
- Before the service listens on anything but `127.0.0.1`, give it a
  username and password: [Keeping it private](serve.md#keeping-it-private)
  says how, and why it matters even on a network you trust.
- [Tutorial: crawl with a checkpoint](tutorial-checkpoints.md) shows what
  a checkpoint keeps.
