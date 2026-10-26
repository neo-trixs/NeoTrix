/* nt_web_engine.js — nt_synth.rs 的浏览器镜像（同一份规则，两个运行时）。
 *
 * 约束（与 Rust 侧逐条对齐，改动必须双边同步）：
 * 1. SplitMix64 用 BigInt 做 64 位环绕运算，避免 JS Number 丢精度。
 * 2. 三个内核的 setup / validateAction / applyAction / legalActions / 终局判定
 *    与 `nt_synth.rs` 同序同判据；随机数消费顺序也必须一致。
 * 3. 状态指纹（fingerprint）是跨运行时对账的唯一口径，格式改动须同步
 *    `plugins/scripts/ops/nt_game_web_parity.mjs` 与 Rust 侧测试夹具。
 */
(function (root, factory) {
  'use strict';
  var api = factory();
  if (root) { root.NtGameEngine = api; }
  if (typeof module === 'object' && module && module.exports) { module.exports = api; }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  var MIX = 0x9E3779B97F4A7C15n;
  var LADDER = [10, 15, 20, 30, 40, 50, 60, 80, 100];
  var DIRS = ['left', 'right', 'up', 'down'];
  var OK = { ok: true, reason: null };

  function u64(value) { return BigInt.asUintN(64, value); }

  function asSeed(value) {
    if (typeof value === 'bigint') { return u64(value); }
    if (typeof value === 'string') {
      try { return u64(BigInt(value)); } catch (e) { return 0n; }
    }
    if (typeof value === 'number' && isFinite(value)) { return u64(BigInt(Math.trunc(value))); }
    return 0n;
  }

  function mixedSeed(seed, salt) {
    return u64(asSeed(seed) + u64(asSeed(salt) * MIX));
  }

  function Rng(state) { this.state = asSeed(state); }

  Rng.prototype.nextU64 = function () {
    this.state = u64(this.state + MIX);
    var z = this.state;
    z = u64((z ^ (z >> 30n)) * 0xBF58476D1CE4E5B9n);
    z = u64((z ^ (z >> 27n)) * 0x94D049BB133111EBn);
    return u64(z ^ (z >> 31n));
  };

  Rng.prototype.below = function (n) {
    if (!n) { return 0; }
    return Number(this.nextU64() % BigInt(n));
  };

  Rng.prototype.shuffle = function (items) {
    for (var i = items.length - 1; i >= 1; i -= 1) {
      var j = this.below(i + 1);
      var tmp = items[i];
      items[i] = items[j];
      items[j] = tmp;
    }
  };

  function reject(reason) { return { ok: false, reason: reason }; }

  function isInteger(value) {
    return typeof value === 'number' && isFinite(value) && Math.floor(value) === value;
  }

  function allFilled(cells) {
    for (var i = 0; i < cells.length; i += 1) {
      if (cells[i] === 0) { return false; }
    }
    return true;
  }

  function hasLine(cells, w, h, index, player, length) {
    if (!w || !h || index >= cells.length) { return false; }
    var x0 = index % w;
    var y0 = Math.floor(index / w);
    var dirs = [[1, 0], [0, 1], [1, 1], [1, -1]];
    for (var d = 0; d < dirs.length; d += 1) {
      var dx = dirs[d][0];
      var dy = dirs[d][1];
      var count = 1;
      for (var s = 0; s < 2; s += 1) {
        var sign = s === 0 ? 1 : -1;
        var step = 1;
        for (;;) {
          var x = x0 + dx * step * sign;
          var y = y0 + dy * step * sign;
          if (x < 0 || y < 0 || x >= w || y >= h) { break; }
          if (cells[y * w + x] !== player) { break; }
          count += 1;
          step += 1;
        }
      }
      if (count >= length) { return true; }
    }
    return false;
  }

  function slideLine(cells) {
    var vals = [];
    for (var i = 0; i < cells.length; i += 1) {
      if (cells[i] !== 0) { vals.push(cells[i]); }
    }
    var merged = [];
    var gained = 0;
    var k = 0;
    while (k < vals.length) {
      if (k + 1 < vals.length && vals[k] === vals[k + 1]) {
        if (vals[k] <= 0x7FFFFFFF) {
          var doubled = vals[k] * 2;
          merged.push(doubled);
          gained += doubled;
        } else {
          merged.push(vals[k]);
        }
        k += 2;
      } else {
        merged.push(vals[k]);
        k += 1;
      }
    }
    for (var c = 0; c < cells.length; c += 1) {
      cells[c] = c < merged.length ? merged[c] : 0;
    }
    return gained;
  }

  function slideLineOf(state, w, h, line, dir) {
    var cells = [];
    var i;
    if (dir === 'left' || dir === 'right') {
      for (i = 0; i < w; i += 1) { cells.push(state.grid[line * w + i]); }
      if (dir === 'right') { cells.reverse(); }
    } else {
      for (i = 0; i < h; i += 1) { cells.push(state.grid[i * w + line]); }
      if (dir === 'down') { cells.reverse(); }
    }
    var gained = slideLine(cells);
    if (dir === 'right' || dir === 'down') { cells.reverse(); }
    if (dir === 'left' || dir === 'right') {
      for (i = 0; i < cells.length; i += 1) { state.grid[line * w + i] = cells[i]; }
    } else {
      for (i = 0; i < cells.length; i += 1) { state.grid[i * w + line] = cells[i]; }
    }
    return gained;
  }

  function slideWouldChange(state, w, h, dir) {
    var probe = { grid: state.grid.slice() };
    var line;
    if (dir === 'left' || dir === 'right') {
      for (line = 0; line < h; line += 1) { slideLineOf(probe, w, h, line, dir); }
    } else {
      for (line = 0; line < w; line += 1) { slideLineOf(probe, w, h, line, dir); }
    }
    for (var i = 0; i < probe.grid.length; i += 1) {
      if (probe.grid[i] !== state.grid[i]) { return true; }
    }
    return false;
  }

  function slideApply(state, w, h, dir) {
    var gained = 0;
    var line;
    if (dir === 'left' || dir === 'right') {
      for (line = 0; line < h; line += 1) { gained += slideLineOf(state, w, h, line, dir); }
    } else {
      for (line = 0; line < w; line += 1) { gained += slideLineOf(state, w, h, line, dir); }
    }
    return gained;
  }

  function spawnTile(state) {
    var empties = [];
    for (var i = 0; i < state.grid.length; i += 1) {
      if (state.grid[i] === 0) { empties.push(i); }
    }
    if (!empties.length) { return; }
    var pick = state.rng.below(empties.length);
    var roll = state.rng.below(10);
    state.grid[empties[pick]] = roll === 0 ? 4 : 2;
  }

  function anyMovePossible(state, w, h) {
    for (var i = 0; i < DIRS.length; i += 1) {
      if (slideWouldChange(state, w, h, DIRS[i])) { return true; }
    }
    return false;
  }

  function roundsOf(spec) {
    return spec.win && spec.win.HighestScore ? spec.win.HighestScore.rounds : 5;
  }

  function currentPlayerOf(game) {
    if (game.spec.kernel === 'SlideMerge') { return 0; }
    return game.turn % Math.max(1, game.spec.players);
  }

  function Game(spec, seed, seedSalt) {
    this.spec = spec;
    this.seed = asSeed(seed);
    this.turn = 0;
    this.outcome = null;
    this.core = null;
    this._setup(mixedSeed(this.seed, seedSalt === undefined || seedSalt === null ? spec.seed_salt : seedSalt));
  }

  Game.prototype._setup = function (mixed) {
    var spec = this.spec;
    var w = Math.max(0, spec.board.width | 0);
    var h = Math.max(0, spec.board.height | 0);
    var area = w * h;
    var i;
    if (spec.kernel === 'Placement') {
      var cells = [];
      for (i = 0; i < area; i += 1) { cells.push(0); }
      this.core = { kind: 'placement', cells: cells, moves: 0 };
    } else if (spec.kernel === 'SlideMerge') {
      var grid = [];
      for (i = 0; i < area; i += 1) { grid.push(0); }
      var slide = { kind: 'slide', grid: grid, score: 0, best: 0, rng: new Rng(mixed), moves: 0 };
      spawnTile(slide);
      spawnTile(slide);
      this.core = slide;
    } else if (spec.kernel === 'Draft') {
      var players = Math.max(1, spec.players | 0);
      var rounds = Math.max(1, roundsOf(spec) | 0);
      var handSize = Math.max(rounds, 3);
      var total = Math.max(players * handSize, players);
      var deck = [];
      for (i = 0; i < total; i += 1) {
        deck.push({ id: i, value: LADDER[i % LADDER.length] });
      }
      var rng = new Rng(mixed);
      rng.shuffle(deck);
      var hands = [];
      for (i = 0; i < players; i += 1) { hands.push([]); }
      for (var round = 0; round < handSize; round += 1) {
        for (var p = 0; p < players; p += 1) {
          if (!deck.length) { break; }
          hands[p].push(deck.shift());
        }
      }
      var scores = [];
      for (i = 0; i < players; i += 1) { scores.push(0); }
      this.core = { kind: 'draft', deck: deck, hands: hands, scores: scores, round: 0, moves: 0 };
    } else {
      throw new Error('未知内核: ' + spec.kernel);
    }
    this.turn = 0;
    this.outcome = null;
  };

  Game.prototype.spec_ = function () { return this.spec; };
  Game.prototype.seedText = function () { return this.seed.toString(); };
  Game.prototype.currentPlayer = function () { return currentPlayerOf(this); };
  Game.prototype.isTerminal = function () { return this.outcome !== null; };

  Game.prototype.validate = function (action) {
    if (this.isTerminal()) { return reject('游戏已终局'); }
    var kind = action && action.kind;
    var params = (action && action.params) || {};
    if (this.spec.kernel === 'Placement') {
      if (kind !== 'Claim') { return reject('未知动作种类：' + kind); }
      if (!isInteger(params.cell)) { return reject('动作参数非法：Claim 需要整数参数 cell'); }
      var len = this.core.cells.length;
      if (params.cell < 0 || params.cell >= len) {
        return reject('索引越界：' + params.cell + '（合法区间 0..' + len + '）');
      }
      if (this.core.cells[params.cell] !== 0) {
        return reject('格子 ' + params.cell + ' 已被占据');
      }
      return OK;
    }
    if (this.spec.kernel === 'SlideMerge') {
      if (kind !== 'Move') { return reject('未知动作种类：' + kind); }
      if (typeof params.dir !== 'string') { return reject('动作参数非法：Move 需要字符串参数 dir'); }
      if (DIRS.indexOf(params.dir) < 0) {
        return reject('动作参数非法：Move 的 dir 必须是 up / down / left / right');
      }
      if (!slideWouldChange(this.core, this.spec.board.width, this.spec.board.height, params.dir)) {
        return reject('该方向无格子可滑：' + params.dir);
      }
      return OK;
    }
    if (this.spec.kernel === 'Draft') {
      if (kind !== 'Pick') { return reject('未知动作种类：' + kind); }
      if (!isInteger(params.index)) { return reject('动作参数非法：Pick 需要整数参数 index'); }
      var hand = this.core.hands[this.currentPlayer()] || [];
      if (params.index < 0 || params.index >= hand.length) {
        return reject('索引越界：' + params.index + '（合法区间 0..' + hand.length + '）');
      }
      return OK;
    }
    return reject('未知内核：' + this.spec.kernel);
  };

  Game.prototype.apply = function (action) {
    var check = this.validate(action);
    if (!check.ok) {
      return { applied: false, reward: 0, done: this.isTerminal(), reason: check.reason, turn: this.turn };
    }
    var player = this.currentPlayer();
    var reward = 0;
    var core = this.core;
    var w = this.spec.board.width;
    var h = this.spec.board.height;
    if (core.kind === 'placement') {
      var index = action.params.cell;
      var mark = player + 1;
      core.cells[index] = mark;
      core.moves += 1;
      var line = this.spec.win && this.spec.win.Line ? this.spec.win.Line : null;
      if (line) {
        if (hasLine(core.cells, w, h, index, mark, line.length)) {
          this.outcome = { kind: 'win', player: player };
          reward = 1;
        } else if (allFilled(core.cells)) {
          this.outcome = { kind: 'draw' };
        }
      } else if (allFilled(core.cells)) {
        this.outcome = { kind: 'draw' };
      }
    } else if (core.kind === 'slide') {
      var gained = slideApply(core, w, h, action.params.dir);
      core.score += gained;
      core.moves += 1;
      spawnTile(core);
      var best = 0;
      for (var g = 0; g < core.grid.length; g += 1) {
        if (core.grid[g] > best) { best = core.grid[g]; }
      }
      if (best > core.best) { core.best = best; }
      var target = this.spec.win && this.spec.win.Tile ? this.spec.win.Tile.target : Infinity;
      if (core.best >= target) {
        this.outcome = { kind: 'win', player: 0 };
        reward = 1;
      } else if (!anyMovePossible(core, w, h)) {
        this.outcome = { kind: 'draw' };
      }
    } else if (core.kind === 'draft') {
      var hand = core.hands[player];
      var value = 0;
      if (hand && action.params.index < hand.length) {
        value = hand[action.params.index].value;
        hand.splice(action.params.index, 1);
      }
      core.scores[player] += value;
      core.moves += 1;
      var players = Math.max(1, this.spec.players | 0);
      core.round = Math.floor(core.moves / players);
      if (core.round >= roundsOf(this.spec)) {
        var bestScore = core.scores[0];
        var i;
        for (i = 0; i < core.scores.length; i += 1) {
          if (core.scores[i] > bestScore) { bestScore = core.scores[i]; }
        }
        var winners = [];
        for (i = 0; i < core.scores.length; i += 1) {
          if (core.scores[i] === bestScore) { winners.push(i); }
        }
        if (winners.length === 1) {
          this.outcome = { kind: 'win', player: winners[0] };
          reward = winners[0] === player ? 1 : -1;
        } else {
          this.outcome = { kind: 'draw' };
        }
      }
    }
    this.turn += 1;
    return { applied: true, reward: reward, done: this.isTerminal(), reason: null, turn: this.turn };
  };

  Game.prototype.legalActions = function () {
    if (this.isTerminal()) { return []; }
    var actor = this.currentPlayer();
    var out = [];
    var i;
    if (this.core.kind === 'placement') {
      for (i = 0; i < this.core.cells.length; i += 1) {
        if (this.core.cells[i] === 0) {
          out.push({ kind: 'Claim', params: { cell: i }, actor_id: actor });
        }
      }
      return out;
    }
    if (this.core.kind === 'slide') {
      var w = this.spec.board.width;
      var h = this.spec.board.height;
      for (i = 0; i < DIRS.length; i += 1) {
        if (slideWouldChange(this.core, w, h, DIRS[i])) {
          out.push({ kind: 'Move', params: { dir: DIRS[i] }, actor_id: actor });
        }
      }
      return out;
    }
    var hand = this.core.hands[actor] || [];
    for (i = 0; i < hand.length; i += 1) {
      out.push({ kind: 'Pick', params: { index: i }, actor_id: actor });
    }
    return out;
  };

  Game.prototype._rows = function (values, empty, letter) {
    var w = Math.max(1, this.spec.board.width);
    var rows = [];
    for (var start = 0; start < values.length; start += w) {
      var row = [];
      for (var i = start; i < Math.min(start + w, values.length); i += 1) {
        var v = values[i];
        if (v === 0) {
          row.push(empty);
        } else if (letter) {
          row.push(String.fromCharCode(97 + (v - 1)));
        } else {
          row.push(String(v));
        }
      }
      rows.push(row.join(' '));
    }
    return rows;
  };

  Game.prototype.state = function () {
    var out = {
      kernel: this.spec.kernel,
      turn: this.turn,
      currentPlayer: this.currentPlayer(),
      terminal: this.isTerminal(),
      outcome: this.outcome,
      legalActions: this.legalActions()
    };
    if (this.core.kind === 'placement') {
      out.cells = this.core.cells.slice();
      out.board = this._rows(this.core.cells, '.', true);
      out.scores = [];
    } else if (this.core.kind === 'slide') {
      out.grid = this.core.grid.slice();
      out.board = this._rows(this.core.grid, '.', false);
      out.score = this.core.score;
      out.best = this.core.best;
      out.scores = [this.core.score];
    } else {
      var rounds = roundsOf(this.spec);
      out.board = ['round ' + (this.core.round + 1) + '/' + rounds];
      out.scores = this.core.scores.slice();
      out.round = this.core.round;
      out.hands = this.core.hands.map(function (hand) {
        return hand.map(function (card) { return { id: card.id, value: card.value }; });
      });
      out.privateHand = (this.core.hands[this.currentPlayer()] || []).slice();
    }
    return out;
  };

  Game.prototype.viewFor = function (player) {
    var view = this.state();
    view.agent_id = player;
    delete view.privateHand;
    if (this.core.kind === 'draft') {
      var hands = this.core.hands;
      var mine = hands[player] || [];
      var others = 0;
      for (var i = 0; i < hands.length; i += 1) {
        if (i !== player) { others += hands[i].length; }
      }
      view.private_hand = mine.map(function (card) { return { id: card.id, value: card.value }; });
      view.opponent_hand_size = others;
      delete view.hands;
    } else {
      view.private_hand = [];
      view.opponent_hand_size = 0;
    }
    return view;
  };

  function outcomeText(outcome) {
    if (!outcome) { return 'null'; }
    return outcome.kind === 'win' ? 'win:' + outcome.player : 'draw';
  }

  Game.prototype.fingerprint = function () {
    var outcome = outcomeText(this.outcome);
    if (this.core.kind === 'placement') {
      return 'placement|turn=' + this.turn + '|outcome=' + outcome
        + '|cells=' + this.core.cells.join(',') + '|moves=' + this.core.moves;
    }
    if (this.core.kind === 'slide') {
      return 'slide_merge|turn=' + this.turn + '|outcome=' + outcome
        + '|grid=' + this.core.grid.join(',') + '|score=' + this.core.score
        + '|best=' + this.core.best + '|moves=' + this.core.moves
        + '|rng=' + this.core.rng.state.toString();
    }
    var hands = this.core.hands.map(function (hand) {
      return hand.map(function (card) { return card.id + ':' + card.value; }).join(',');
    }).join(';');
    return 'draft|turn=' + this.turn + '|outcome=' + outcome
      + '|hands=' + hands + '|scores=' + this.core.scores.join(',')
      + '|round=' + this.core.round + '|moves=' + this.core.moves;
  };

  // 只含公开状态的指纹（页面上显示的版本）：完整的 fingerprint() 带私有手牌，
  // 在本地同屏对局里会剧透，故 UI 用这一份；验证脚本用 fingerprint()。
  Game.prototype.publicFingerprint = function () {
    var outcome = outcomeText(this.outcome);
    if (this.core.kind !== 'draft') { return this.fingerprint(); }
    var sizes = this.core.hands.map(function (hand) { return hand.length; }).join(',');
    return 'draft|turn=' + this.turn + '|outcome=' + outcome
      + '|scores=' + this.core.scores.join(',')
      + '|round=' + this.core.round + '|moves=' + this.core.moves
      + '|hand_sizes=' + sizes;
  };

  Game.prototype.reset = function (seed) {
    var next = seed === undefined || seed === null ? this.seed : asSeed(seed);
    this.seed = next;
    this._setup(mixedSeed(next, asSeed(this.spec.seed_salt)));
    return this.state();
  };

  Game.prototype.text = function () {
    var view = this.viewFor(this.currentPlayer());
    var lines = [this.spec.name + ' | turn ' + view.turn];
    for (var i = 0; i < view.board.length; i += 1) { lines.push(view.board[i]); }
    if (view.scores && view.scores.length) { lines.push('scores: ' + view.scores.join(' ')); }
    if (view.private_hand && view.private_hand.length) {
      lines.push('your hand: ' + view.private_hand.map(function (c) { return '#' + c.id + '=' + c.value; }).join(', '));
      lines.push('opponent holds ' + view.opponent_hand_size + ' card(s)');
    }
    return lines.join('\n');
  };

  return {
    version: 1,
    createGame: function (spec, seed, seedSalt) { return new Game(spec, seed, seedSalt); },
    Rng: Rng
  };
});
