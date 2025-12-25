# Kotlin Integration Guide

## Add Cache Client to PermissionSetFinder

### 1. Add AuthzCacheClient Dependency

```kotlin
class PermissionSetFinder(
    private val permissionSetRepository: PermissionSetRepository,
    private val permissionSetAssignmentRepository: PermissionSetAssignmentRepository,
    private val relationshipRepository: RelationshipRepository,
    private val transitivePermissionsNamespaceConfigMap: MapOfTenantIdToNamespaceToTransitivePermissionsConfig,
    private val dispatcher: CoroutineDispatcher,
    private val authzCacheClient: AuthzCacheClient? = null  // NEW: Optional
)
```

### 2. Add Cache Check at Line ~320

**Location**: Inside `getPermissionSetIDs()`, before the transitive permissions block

```kotlin
// Around line 298, add:
val useCacheForTransitive = authzCacheClient != null

if (useCacheForTransitive) {
    logger.info { "Attempting to use cache for transitive permissions" }

    val cachedPairs = authzCacheClient?.computePairs(
        context.tenantId,
        subjectSrn,
        resourceSrn
    )

    if (cachedPairs != null) {
        logger.info { "Cache HIT: Got ${cachedPairs.size} pairs from cache" }

        // Use cached pairs instead of full traversal
        for (pair in cachedPairs) {
            // Query PSA for only these specific pairs
            val pairSubjectSrn = Srn.parse(pair.principal)
            val pairResourceSrn = Srn.parse(pair.scope)

            launchForChannel(channel, concurrentQueries) {
                getPermissionsForPair(pairResourceSrn, pairSubjectSrn, context)
            }
        }

        // Skip the full transitive traversal below
        return@launch
    } else {
        logger.info { "Cache MISS: Falling back to full traversal" }
    }
}

// Existing full traversal code continues here...
```

### 3. Add Helper Method

```kotlin
private fun getPermissionsForPair(
    resourceSrn: Srn,
    subjectSrn: Srn,
    context: ExecutionContext
): Sequence<List<String>> {
    return permissionSetAssignmentRepository.getPermissionSetAssignments(
        resourceSrn,
        subjectSrn
    ).map { it.map { psa -> psa.permissionSet } }
}
```

### 4. Wire Up Dependency

In your DI configuration:

```kotlin
@Bean
fun authzCacheClient(): AuthzCacheClient {
    return AuthzCacheClient(
        cacheUrl = System.getenv("AUTHZ_CACHE_URL") ?: "http://localhost:8080",
        enabled = System.getenv("AUTHZ_CACHE_ENABLED")?.toBoolean() ?: false
    )
}

@Bean
fun permissionSetFinder(
    permissionSetRepository: PermissionSetRepository,
    permissionSetAssignmentRepository: PermissionSetAssignmentRepository,
    relationshipRepository: RelationshipRepository,
    transitivePermissionsNamespaceConfigMap: MapOfTenantIdToNamespaceToTransitivePermissionsConfig,
    dispatcher: CoroutineDispatcher,
    authzCacheClient: AuthzCacheClient
): PermissionSetFinder {
    return PermissionSetFinder(
        permissionSetRepository,
        permissionSetAssignmentRepository,
        relationshipRepository,
        transitivePermissionsNamespaceConfigMap,
        dispatcher,
        authzCacheClient  // Pass cache client
    )
}
```

## Environment Variables

```bash
# Enable cache
AUTHZ_CACHE_ENABLED=true
AUTHZ_CACHE_URL=http://authz-cache:8080

# Disable cache (use DynamoDB)
AUTHZ_CACHE_ENABLED=false
```

## Testing

```bash
# Test with cache
AUTHZ_CACHE_ENABLED=true curl ...

# Test without cache
AUTHZ_CACHE_ENABLED=false curl ...

# Compare latencies
```

---

**Next**: For write-through, we need an endpoint that updates BOTH PSA table AND cache. Should I create that?
