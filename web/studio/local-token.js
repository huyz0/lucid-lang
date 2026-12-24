// Runs inside `twg env --exec`, which gives it the sign-in. It passes on only
// what Bitbucket needs, since twg also hands out a token for other products.
const { TWG_BBC_TOKEN: token, TWG_BBC_USER: user } = process.env;
console.log("\n@@" + JSON.stringify({ token, user }) + "@@");
