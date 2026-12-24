---
slug: /local-studio
---

# Studio on your computer

[Studio on this site](https://huyz0.github.io/qedo/studio/) needs no installation, but it opens only public GitHub repositories. A Studio that runs on your own computer opens your private ones too, with the sign-in of GitHub's command line, `gh`. It also opens repositories on Bitbucket Cloud, with the sign-in of Atlassian's command line, `twg`. Otherwise the two are the same.

It works on Windows, macOS and Linux. There is no app to download: you start it from the source code of Qedo.

## Start Studio

Install [git](https://git-scm.com) and [Node.js](https://nodejs.org) 24.14 or later. Then run:

```sh
git clone https://github.com/huyz0/qedo
cd qedo/web/studio
npm start
```

Studio opens in your browser. Leave the terminal open while you use it, and press `Ctrl C` there to stop it. **Save your models first**, because Studio keeps drafts in memory only.

The next time, only the last two commands are needed. If PowerShell on Windows says that running scripts is disabled, use `npm.cmd start`.

## Open a private GitHub repository

1. Install [`gh`](https://cli.github.com). If Studio is running, save your models and stop it.
2. Open a new terminal window, so that the terminal finds `gh`. Run `gh auth login`, choose **GitHub.com** and follow the steps.
3. In the same window, go to the folder `qedo/web/studio` and run `npm start`.
4. In Studio choose **Repository**, then **GitHub**. It says who is signed in.
5. Enter `owner/name`, or paste the address of a repository, branch, folder or file.

Then pick a model. The [Studio guide](generated/studio-guide.md#open-a-github-repository) says what else Studio does with repositories.

## Open a Bitbucket repository

1. Install [`twg`](https://developer.atlassian.com/cloud/twg-cli/). If Studio is running, save your models and stop it.
2. Open a new terminal window and run `twg login`.
3. Run `twg setup bitbucket`. It asks for a separate token for Bitbucket, which `twg login` does not give. When you create the token, allow it to read your user (`read:user:bitbucket`, which `twg` checks) and your repositories (`read:repository:bitbucket`).
4. In the same window, go to the folder `qedo/web/studio` and run `npm start`.
5. In Studio choose **Repository**, then **Bitbucket**. It says who is signed in.
6. Enter `workspace/name`, or paste an address from bitbucket.org.

Studio needs this sign-in for public repositories on Bitbucket too. Bitbucket Data Center, which companies run themselves, does not work.

## Open a repository at the start

```sh
npm start -- owner/name
npm start -- https://bitbucket.org/workspace/name
```

`owner/name` means GitHub. For Bitbucket, use the whole address.

## If something does not work

| Studio says | What to do |
| --- | --- |
| Install `gh` or `twg` | Follow the steps above. Studio finds a new program only after a start in a new terminal window. |
| Run `git pull` | Your copy of the source code and the page do not fit together. Save your models, stop Studio, and run `git pull` and `npm start`. If you built Studio yourself, build it again before `npm start`, or delete the folder `web/studio/dist`. |
| Run `gh auth login`, `twg login` or `twg setup bitbucket` | Do so in another terminal, then choose **Check again**. |
| Update `gh` or `twg` | Install the newest version. Packages of Linux distributions are often old. |
| No repository that your account can see | Check the name. `gh auth status` shows your accounts, and `gh auth switch` changes to another one. For Bitbucket, `twg setup bitbucket --force` replaces the token. |
| Bitbucket refuses to show this | The token may not read repositories. Create one that may, and save it with `twg setup bitbucket --force`. |
| This organization wants you to approve `gh` | Follow the link, approve it and open the repository again. |
| Studio has stopped | Save your models, run `npm start` again and use the address in the terminal. |

## What happens to your sign-in

- Studio asks `gh` or `twg` for its token when it needs it, and keeps it in the memory of the program in your terminal. It does not save the token, and the page in your browser never gets it.
- It sends each token only to its own site, GitHub or Bitbucket, and only to read. It never writes to a repository.
- Models are checked in your browser. Nothing that you open is sent to us or to anybody else.
- Only programs on your computer can reach Studio, and only with the key in its address. The key is new at each start. Do not share the address: **Copy link to this model** in the menu of a model gives you one on github.com or bitbucket.org instead.

## Options

| Command | Effect |
| --- | --- |
| `npm start -- --port 8000` | Uses another port instead of 7333, from 1024 up. |
| `npm start -- --no-open` | Leaves the browser alone. Open the address in the terminal yourself. |
| `npm start -- --help` | Lists the options. |

## Updates

`npm start` downloads the newest page of Studio from this site, and uses the last copy when you are offline. The program that serves it comes from your copy of the source code. To update that, run `git pull`. If the two do not fit together, Studio opens only public GitHub repositories, and tells you so when you choose **GitHub**.

To build the page yourself as well, follow [the steps in the repository](https://github.com/huyz0/qedo/blob/main/web/studio/README.md#build-from-a-fresh-checkout). `npm start` then uses your build, so build it again after each `git pull`.
