import { describe, expect, it } from 'vitest';
import type { FlowConfig } from '../ipc';
import { finishTarget, flowBranch, lfsPatternFor } from './linked';

const flow: FlowConfig = { main: 'main', develop: 'develop', feature: 'feature/', release: 'release/', hotfix: 'hotfix/', bugfix: 'bugfix/', support: 'support/', versionTag: 'v' };

describe('git flow branches', () => {
  it('recognizes feature, release and hotfix branches', () => {
    expect(flowBranch(flow, 'feature/login')).toEqual({ kind: 'feature', name: 'login' });
    expect(flowBranch(flow, 'release/1.2.0')).toEqual({ kind: 'release', name: '1.2.0' });
    expect(flowBranch(flow, 'hotfix/1.2.1')).toEqual({ kind: 'hotfix', name: '1.2.1' });
    expect(flowBranch(flow, 'bugfix/crash')).toEqual({ kind: 'bugfix', name: 'crash' });
    expect(flowBranch(flow, 'support/1.x')).toEqual({ kind: 'support', name: '1.x' });
    expect(flowBranch(flow, 'feature/')).toBeNull();
    expect(flowBranch(flow, 'develop')).toBeNull();
    expect(flowBranch(null, 'feature/login')).toBeNull();
  });
});

describe('lfsPatternFor', () => {
  it('suggests the extension, or the path', () => {
    expect(lfsPatternFor('art/cover.psd')).toBe('*.psd');
    expect(lfsPatternFor('data/model.tar.gz')).toBe('*.gz');
    expect(lfsPatternFor('bin/tool')).toBe('bin/tool');
    expect(lfsPatternFor('.env')).toBe('.env');
  });
});

describe('finishTarget', () => {
  it('sends a hotfix into the release in progress', () => {
    expect(finishTarget(flow, 'bugfix', 'x', [])).toBe('“develop”');
    expect(finishTarget(flow, 'hotfix', '1.0.1', [])).toBe('“main” (tagged v1.0.1), then into “develop”');
    expect(finishTarget(flow, 'hotfix', '1.0.1', ['release/2.0'])).toContain('“release/2.0”');
    expect(finishTarget(flow, 'release', '2.0', ['release/2.0'])).toBe('“main” (tagged v2.0), then into “develop”');
  });
});
