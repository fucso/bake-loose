const sharedTrialPath = (trialId: string): string => `/shared/${trialId}`

const sharedTrialUrl = (trialId: string): string => `${window.location.origin}${sharedTrialPath(trialId)}`

export { sharedTrialPath, sharedTrialUrl }
