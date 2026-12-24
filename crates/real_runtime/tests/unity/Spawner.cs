using System.Collections;
using System.Collections.Generic;
using UnityEngine;
using Random = UnityEngine.Random;

public class Spawner : MonoBehaviour
{
    [SerializeField] private GameObject enemyPrefab;
    [SerializeField] private Transform[] spawnPoints;
    [Min(0.1f)] public float interval = 0.5f;
    public int waveSize = 3;

    private readonly List<GameObject> alive = new List<GameObject>();

    private IEnumerator Start()
    {
        Debug.Log("Get ready");
        yield return new WaitForSeconds(0.5f);
        yield return StartCoroutine(SpawnWave());
        yield return new WaitUntil(() => alive.TrueForAll(enemy => enemy == null));
        Debug.Log("Wave over");
    }

    private IEnumerator SpawnWave()
    {
        for (int i = 0; i < waveSize; i++)
        {
            Transform point = spawnPoints[i % spawnPoints.Length];
            GameObject enemy = Instantiate(enemyPrefab, point.position, point.rotation, transform);
            enemy.name = "Enemy " + (i + 1);
            enemy.GetComponent<Enemy>().Init(Random.Range(2, 3));
            alive.Add(enemy);
            yield return new WaitForSeconds(interval);
        }
    }
}
