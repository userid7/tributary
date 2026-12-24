export const agentMarker = {
  via: (keyName) => `via ${keyName}`,
  madeBy: 'Made by',
  withYourKey: 'with your API key.',
  withOwnerKey: (owner) => `with ${owner}'s API key.`,
  withKey: 'with an API key.',
  agentPrefix: 'Agent:',
  agentSuffix: ', as it named itself.',
  label: (keyName, owner, isMe, client) => {
    const who = isMe ? 'your API key' : owner ? `${owner}'s API key` : 'an API key'
    const base = `Made by ${keyName} with ${who}.`
    return client ? `${base} Agent: ${client}, as it named itself.` : base
  },
}
