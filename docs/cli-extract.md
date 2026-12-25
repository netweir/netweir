# netweir extract

Read a page's product, job, article or other item without selectors, as JSON.

## Usage

```shell
netweir extract [-h]
                [--type {product,product-list,product-navigation,job-posting,job-posting-navigation,article,article-list,article-navigation,forum-thread,business-place,real-estate,social-media-post,serp,page-content}]
                [--field-names {snake,zyte}] [--profile PROFILE] [--proxy PROXY]
                [--timeout TIMEOUT] [--header 'NAME: VALUE'] [--browser]
                [--engine {chrome,firefox}]
                url
```

## Arguments

| Argument | What it is |
|---|---|
| `url` | the page to read |

## Options

| Option | Default | What it does |
|---|---|---|
| `--type` `{product,product-list,product-navigation,job-posting,job-posting-navigation,article,article-list,article-navigation,forum-thread,business-place,real-estate,social-media-post,serp,page-content}` |  | what to read (default: what the page looks like) |
| `--field-names` `{snake,zyte}` | `snake` | zyte writes the common schema's camelCase names |
| `--profile` `PROFILE` |  | the browser to look like (default chrome) |
| `--proxy` `PROXY` |  | send the request through this proxy |
| `--timeout` `TIMEOUT` | `30.0` | seconds (default 30) |
| `--header` `'NAME: VALUE'` |  | add a request header |
| `--browser` |  | load the page in Chrome and take its HTML |
| `--engine` `{chrome,firefox}` |  | load the page in this browser: chrome or firefox (implies --browser) |

## More

<!-- hand-written: kept when the page is regenerated -->
[Trying a page](shell.md#extract) covers `netweir extract` in full, with examples.
<!-- end of hand-written part -->
