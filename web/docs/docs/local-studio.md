---
slug: /local-studio
---

# Studio on your computer

[Studio on this site](https://huyz0.github.io/qedo/studio/) needs no installation, but it opens only public GitHub repositories. A Studio that runs on your own computer opens your private ones too, with the sign-in of GitHub's command line, `gh`. Otherwise the two are the same.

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

## Open a private repository

1. Install [`gh`](https://cli.github.com). If Studio is running, save your models and stop it.
2. Open a new terminal window, so that the terminal finds `gh`. Run `gh auth login`, choose **GitHub.com** and follow the steps.
3. In the same window, go to the folder `qedo/web/studio` and run `npm start`.
4. In Studio choose **GitHub**. It says who is signed in.
5. Enter `owner/name`, or paste the address of a repository, branch, folder or file.

Then pick a model. The [Studio guide](generated/studio-guide.md#open-a-github-repository) says what else Studio does with repositories.

To open a repository when Studio starts, name it:

```sh
npm start -- owner/name
```

| Studio says | What to do |
| --- | --- |
| Install `gh` | Follow the steps above. Studio finds a new program only after a start in a new terminal window. |
| Run `git pull` | Your copy of the source code and the page do not fit together. Save your models, stop Studio, and run `git pull` and `npm start`. If you built Studio yourself, build it again before `npm start`, or delete the folder `web/studio/dist`. |
| Run `gh auth login` | Do so in another terminal, then choose **Check again**. |
| Update `gh` | Install the newest version. Packages of Linux distributions are often old. |
| No repository that your account can see | Check the name. `gh auth status` shows your accounts, and `gh auth switch` changes to another one. |
| This organization wants you to approve `gh` | Follow the link, approve it and open the repository again. |
| Studio has stopped | Save your models, run `npm start` again and use the address in the terminal. |

## What happens to your sign-in

- Studio asks `gh` for its token when it needs it, and keeps it in the memory of the program in your terminal. It does not save the token, and the page in your browser never gets it.
- It sends the token only to GitHub, and only to read. It never writes to a repository.
- Models are checked in your browser. Nothing that you open is sent to us or to anybody else.
- Only programs on your computer can reach Studio, and only with the key in its address. The key is new at each start. Do not share the address: **Copy link to this model** in the menu of a model gives you one on github.com instead.

## Options

| Command | Effect |
| --- | --- |
| `npm start -- --port 8000` | Uses another port instead of 7333, from 1024 up. |
| `npm start -- --no-open` | Leaves the browser alone. Open the address in the terminal yourself. |
| `npm start -- --help` | Lists the options. |

## Updates

`npm start` downloads the newest page of Studio from this site, and uses the last copy when you are offline. The program that serves it comes from your copy of the source code. To update that, run `git pull`. If the two do not fit together, Studio opens only public repositories, and tells you so when you choose **GitHub**.

To build the page yourself as well, follow [the steps in the repository](https://github.com/huyz0/qedo/blob/main/web/studio/README.md#build-from-a-fresh-checkout). `npm start` then uses your build, so build it again after each `git pull`.
