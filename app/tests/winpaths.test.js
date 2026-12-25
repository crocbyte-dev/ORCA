import test from 'node:test';
import assert from 'node:assert/strict';
import { trimFolder, baseName, isAbsPath, inProject, tildePath, attachText, uriListToPaths, folderNeedsOk } from '../src/lib/logic.js';
import { filePathOf } from '../src/lib/chatlogic.js';

test('folder names on both systems', () => {
  assert.equal(trimFolder('E:\\lab\\app\\'), 'E:\\lab\\app');
  assert.equal(trimFolder('E:\\'), 'E:\\', 'the drive itself');
  assert.equal(trimFolder('/a/b/'), '/a/b');
  assert.equal(baseName('E:\\lab\\app'), 'app');
  assert.equal(baseName('E:/lab/app/'), 'app');
  assert.equal(baseName('/x/app'), 'app');
  assert.ok(isAbsPath('E:\\x') && isAbsPath('/x') && !isAbsPath('src/x') && !isAbsPath(null));
});

test('Windows project folders: case and slashes do not matter, look-alikes do', () => {
  assert.ok(inProject('e:/lab/App/src', ['E:\\lab\\app']));
  assert.ok(inProject('E:\\x', ['E:\\']));
  assert.ok(!inProject('E:\\lab\\app-2', ['E:\\lab\\app']));
  assert.ok(!folderNeedsOk('C:\\Users\\Me', 'C:\\Users\\Me', []));
  assert.equal(tildePath('C:\\Users\\Me\\a', 'C:\\Users\\Me'), '~\\a');
});

test('Windows files: attach, drop and open', () => {
  assert.equal(attachText(['E:\\a\\b.png', 'E:\\a b\\c.png']), 'E:\\a\\b.png "E:\\a b\\c.png" ');
  assert.deepEqual(uriListToPaths('file:///E:/a%20b.png'), ['E:/a b.png']);
  assert.equal(filePathOf('E:\\lab\\x.js:12'), 'E:\\lab\\x.js');
  assert.equal(filePathOf('file:///E:/a%20b/x.md'), 'E:/a b/x.md');
  assert.equal(filePathOf('https://a.b/c.md'), null);
});
