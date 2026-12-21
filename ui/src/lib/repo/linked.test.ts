import { describe, expect, it } from 'vitest';
import type { FlowConfig } from '../ipc';
import { flowBranch, lfsPatternFor } from './linked';

const flow: FlowConfig = { main: 'main', develop: 'develop', feature: 'feature/', release: 'release/', hotfix: 'hotfix/', versionTag: 'v' };

describe('git flow branches', () => {
  it('recognizes feature, release and hotfix branches', () => {
    expect(flowBranch(flow, 'feature/login')).toEqual({ kind: 'feature', name: 'login' });
    expect(flowBranch(flow, 'release/1.2.0')).toEqual({ kind: 'release', name: '1.2.0' });
    expect(flowBranch(flow, 'hotfix/1.2.1')).toEqual({ kind: 'hotfix', name: '1.2.1' });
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
