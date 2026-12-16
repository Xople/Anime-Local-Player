import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PartyRoom } from '../src/services/partyRoom.ts';

function open(protectedMode = false, windowSharing = false) {
  const room = new PartyRoom(true, protectedMode, windowSharing);
  room.online('https://example.org/' + 'a'.repeat(32) + '/join', true);
  return room;
}
const key = room => room.state.link.slice(-32);
async function accept(room, control = true) {
  const waiting = room.admit(key(room), 'Friend');
  room.decide(true, control);
  return await waiting;
}

test('a ticket can be presented once, even with parallel requests', async () => {
  const room = open();
  const ticket = key(room);
  assert.equal(await room.admit(undefined, 'Guest'), undefined);
  const waiting = room.admit(ticket, 'Friend');
  assert.equal(room.state.link, '');
  assert.equal(await room.admit(ticket, 'Second'), undefined);
  assert.equal(room.state.request.name, 'Friend');
  room.decide(false);
  assert.equal(await waiting, undefined);
  assert.notEqual(key(room), ticket);
  assert.equal(await room.admit(ticket, 'Replay'), undefined);
  const next = key(room);
  room.renew();
  assert.equal(await room.admit(next, 'Replay'), undefined);
  const final = room.admit(key(room), 'Pending');
  room.close();
  assert.equal(await final, undefined);
  assert.equal(room.state.link, '');
});

test('no membership past the deadline or after closing the room', async t => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'] });
  const room = open(true);
  const ticket = key(room);
  assert.ok(room.state.code.endsWith(ticket));
  const pending = room.admit(ticket, 'Guest');
  t.mock.timers.tick(45001);
  room.decide(true, true);
  assert.equal(await pending, undefined);
  assert.equal(room.state.guests.length, 0);
  assert.notEqual(key(room), ticket);
  room.close();
  assert.equal(room.state.code, '');
  assert.equal(await room.admit(ticket, 'Guest'), undefined);
});

test('capacity includes pending connections and removing a member releases a slot', async () => {
  const room = open();
  for (let i = 0; i < 4; i++) assert.ok(await accept(room));
  assert.equal(room.state.link, '');
  assert.equal(await room.admit('', 'Other'), undefined);
  room.forget(room.state.guests[0].id);
  assert.ok(key(room));
  room.close();
});

test('host checks control rights, validates commands and owns the chat identity', async () => {
  const room = open();
  const member = await accept(room, false);
  const sent = [], commands = [];
  const channel = { readyState: 'open', bufferedAmount: 0, send: data => sent.push(JSON.parse(data)) };
  room.onControl = cmd => commands.push(cmd);
  room.attach(member, channel, () => room.forget(member.id));
  const send = msg => channel.onmessage({ data: JSON.stringify(msg) });
  const play = { type: 'control', action: 'play' };
  send(play);
  assert.equal(commands.length, 0);
  room.permission(member, true);
  send({ type: 'control', action: 'seek', time: -12 });
  send({ type: 'control', action: 'open' });
  send(play);
  assert.deepEqual(commands.map(c => c.action), ['play']);
  room.permission(member, false);
  send({ type: 'chat', name: 'Host', text: 'Hello', host: true });
  assert.equal(sent.at(-1).name, 'Friend');
  assert.equal(sent.at(-1).host, false);
  room.remove(member.id);
  send({ type: 'chat', text: 'gone' });
  assert.equal(room.state.lines.length, 1);
  room.close();
  assert.equal(room.state.lines.length, 0);
});

test('Netflix room invitations allow window sharing while retaining a desktop sync code', async () => {
  const room = open(true, true);
  const first = key(room);
  assert.equal(new URL(room.state.link).hash, '#room-' + first);
  assert.ok(room.state.code.endsWith(first));
  await accept(room);
  assert.notEqual(key(room), first);
  assert.ok(room.state.code.endsWith(key(room)));
  assert.match(room.state.link, /#room-/);
  assert.match(open(true).state.link, /#sync-/);
  assert.match(open(false, true).state.link, /#watch-/);
  assert.equal(new PartyRoom(false, true, true).windowSharing, false);
  room.close();
});
